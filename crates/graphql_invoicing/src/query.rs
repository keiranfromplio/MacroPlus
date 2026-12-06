//! Viewer-scoped invoicing reads.

use std::sync::Arc;

use async_graphql::{Context, ID, Object};
use chrono::{DateTime, Utc};
use graphql_common::{parse_id, parse_limit};
use invoicing::domain::models::{
    CustomerCursor, CustomerQuery, InvoiceCursor, InvoiceQuery, InvoicingError, MAX_PAGE_SIZE,
    ProductCursor, ProductQuery,
};
use models_pagination::Base64Str;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    GraphqlInvoicing, GraphqlInvoicingAccess, GraphqlInvoicingCustomer,
    GraphqlInvoicingCustomerPage, GraphqlInvoicingCustomerStatus, GraphqlInvoicingMemberAccess,
    GraphqlInvoicingProduct, GraphqlInvoicingProductPage, GraphqlInvoicingResolvedPrice,
    GraphqlInvoicingSettings, GraphqlInvoicingTaxRate, bad_input,
    context::{self, InvoicingGraphqlContext},
    graphql_error,
    invoice_inputs::parse_date,
    invoice_objects::{
        GraphqlInvoicingInvoice, GraphqlInvoicingInvoicePage, GraphqlInvoicingInvoiceStatus,
        GraphqlInvoicingRecurringService,
    },
};

/// Default page size for the catalogue and customer lists.
const DEFAULT_PAGE_SIZE: i32 = 50;

/// The signed-in viewer's team's invoicing; null when they belong to no team.
#[tracing::instrument(skip_all, err(Debug))]
pub async fn resolve_invoicing(
    ctx: &Context<'_>,
) -> async_graphql::Result<Option<GraphqlInvoicing>> {
    match context::team_receipt(ctx).await? {
        Ok(team) => Ok(Some(GraphqlInvoicing {
            team: Arc::new(team),
        })),
        Err(InvoicingError::AccessDenied) => Ok(None),
        Err(error) => Err(graphql_error(error)),
    }
}

#[derive(Serialize, Deserialize)]
struct ProductCursorWire {
    n: String,
    i: Uuid,
}

#[derive(Serialize, Deserialize)]
struct CustomerCursorWire {
    c: DateTime<Utc>,
    i: Uuid,
}

pub(crate) fn encode_product_cursor(cursor: ProductCursor) -> String {
    Base64Str::encode_json(ProductCursorWire {
        n: cursor.name_key,
        i: cursor.id,
    })
    .type_erase()
}

pub(crate) fn decode_product_cursor(cursor: String) -> async_graphql::Result<ProductCursor> {
    let wire: ProductCursorWire = Base64Str::new_from_string(cursor)
        .decode_json()
        .map_err(|_| bad_input("invalid cursor"))?;
    Ok(ProductCursor {
        name_key: wire.n,
        id: wire.i,
    })
}

pub(crate) fn encode_customer_cursor(cursor: CustomerCursor) -> String {
    Base64Str::encode_json(CustomerCursorWire {
        c: cursor.created_at,
        i: cursor.id,
    })
    .type_erase()
}

pub(crate) fn decode_customer_cursor(cursor: String) -> async_graphql::Result<CustomerCursor> {
    let wire: CustomerCursorWire = Base64Str::new_from_string(cursor)
        .decode_json()
        .map_err(|_| bad_input("invalid cursor"))?;
    Ok(CustomerCursor {
        created_at: wire.c,
        id: wire.i,
    })
}

#[derive(Serialize, Deserialize)]
struct InvoiceCursorWire {
    d: chrono::NaiveDate,
    i: Uuid,
}

pub(crate) fn encode_invoice_cursor(cursor: InvoiceCursor) -> String {
    Base64Str::encode_json(InvoiceCursorWire {
        d: cursor.issue_date,
        i: cursor.id,
    })
    .type_erase()
}

pub(crate) fn decode_invoice_cursor(cursor: String) -> async_graphql::Result<InvoiceCursor> {
    let wire: InvoiceCursorWire = Base64Str::new_from_string(cursor)
        .decode_json()
        .map_err(|_| bad_input("invalid cursor"))?;
    Ok(InvoiceCursor {
        issue_date: wire.d,
        id: wire.i,
    })
}

fn page_limit(limit: Option<i32>) -> async_graphql::Result<u16> {
    let limit = parse_limit(limit, DEFAULT_PAGE_SIZE, i32::from(MAX_PAGE_SIZE))?;
    u16::try_from(limit).map_err(|_| bad_input("limit is too large"))
}

fn services<'a>(ctx: &Context<'a>) -> async_graphql::Result<&'a InvoicingGraphqlContext> {
    ctx.data::<InvoicingGraphqlContext>()
}

/// The viewer's team's invoicing. Every field checks rollout and the
/// viewer's invoicing access; settings changes, tax rates and member access
/// need the team admin or owner role.
#[Object(name = "Invoicing")]
impl GraphqlInvoicing {
    /// The team.
    async fn team_id(&self) -> ID {
        ID(self.team.team_id().to_string())
    }

    /// What the viewer may do; never fails for rollout or access, so the
    /// client can decide whether to show invoicing.
    async fn access(&self, ctx: &Context<'_>) -> async_graphql::Result<GraphqlInvoicingAccess> {
        let access = services(ctx)?
            .service()
            .viewer_access(&self.team)
            .await
            .map_err(graphql_error)?;
        Ok(access.into())
    }

    /// The team's settings, or the defaults before the first save.
    async fn settings(&self, ctx: &Context<'_>) -> async_graphql::Result<GraphqlInvoicingSettings> {
        let settings = services(ctx)?
            .service()
            .settings(&self.team)
            .await
            .map_err(graphql_error)?;
        Ok(settings.into())
    }

    /// Every member's invoicing access. Team admin or owner.
    async fn member_access(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<GraphqlInvoicingMemberAccess>> {
        let members = services(ctx)?
            .service()
            .member_access(&self.team)
            .await
            .map_err(graphql_error)?;
        Ok(members.into_iter().map(Into::into).collect())
    }

    /// The team's tax rates by name.
    async fn tax_rates(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<GraphqlInvoicingTaxRate>> {
        let rates = services(ctx)?
            .service()
            .tax_rates(&self.team)
            .await
            .map_err(graphql_error)?;
        Ok(rates.into_iter().map(Into::into).collect())
    }

    /// A page of the catalogue by name. `search` matches name or SKU,
    /// ignoring case.
    async fn products(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        #[graphql(default)] include_archived: bool,
        after: Option<String>,
        limit: Option<i32>,
    ) -> async_graphql::Result<GraphqlInvoicingProductPage> {
        let query = ProductQuery {
            search,
            include_archived,
            after: after.map(decode_product_cursor).transpose()?,
            limit: page_limit(limit)?,
        };
        let page = services(ctx)?
            .service()
            .products(&self.team, query)
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingProductPage {
            items: page.products.into_iter().map(Into::into).collect(),
            next_cursor: page.next.map(encode_product_cursor),
        })
    }

    /// One product.
    async fn product(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<GraphqlInvoicingProduct> {
        let id = parse_id(id, "id")?;
        let product = services(ctx)?
            .service()
            .product(&self.team, id)
            .await
            .map_err(graphql_error)?;
        Ok(product.into())
    }

    /// A page of the team's customers, newest first. `search` matches the
    /// CRM company's name or domain, ignoring case, and needs CRM access.
    async fn customers(
        &self,
        ctx: &Context<'_>,
        status: Option<GraphqlInvoicingCustomerStatus>,
        search: Option<String>,
        after: Option<String>,
        limit: Option<i32>,
    ) -> async_graphql::Result<GraphqlInvoicingCustomerPage> {
        let query = CustomerQuery {
            status: status.map(Into::into),
            after: after.map(decode_customer_cursor).transpose()?,
            limit: page_limit(limit)?,
            search,
            company_ids: None,
        };
        let page = services(ctx)?
            .service()
            .customers(&self.team, query)
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingCustomerPage {
            items: page
                .customers
                .into_iter()
                .map(|customer| GraphqlInvoicingCustomer {
                    team: Arc::clone(&self.team),
                    customer,
                })
                .collect(),
            next_cursor: page.next.map(encode_customer_cursor),
        })
    }

    /// One customer.
    async fn customer(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<GraphqlInvoicingCustomer> {
        let id = parse_id(id, "id")?;
        let customer = services(ctx)?
            .service()
            .customer(&self.team, id)
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingCustomer {
            team: Arc::clone(&self.team),
            customer,
        })
    }

    /// A CRM company's billing profile; null when it has none.
    async fn company_customer(
        &self,
        ctx: &Context<'_>,
        company_id: ID,
    ) -> async_graphql::Result<Option<GraphqlInvoicingCustomer>> {
        let company_id = parse_id(company_id, "companyId")?;
        let services = services(ctx)?;
        let company = context::company(ctx, services, company_id).await?;
        let customer = services
            .service()
            .company_customer(&self.team, &company)
            .await
            .map_err(graphql_error)?;
        Ok(customer.map(|customer| GraphqlInvoicingCustomer {
            team: Arc::clone(&self.team),
            customer,
        }))
    }

    /// The unit price a line for a product would use: the price typed on
    /// the line, else the customer's own price, else the product's default.
    async fn resolve_price(
        &self,
        ctx: &Context<'_>,
        product_id: ID,
        customer_id: Option<ID>,
        line_price_minor: Option<i64>,
    ) -> async_graphql::Result<GraphqlInvoicingResolvedPrice> {
        let product_id = parse_id(product_id, "productId")?;
        let customer_id = customer_id
            .map(|id| parse_id(id, "customerId"))
            .transpose()?;
        let price = services(ctx)?
            .service()
            .resolve_price(&self.team, customer_id, product_id, line_price_minor)
            .await
            .map_err(graphql_error)?;
        Ok(price.into())
    }

    /// A customer's recurring services, oldest first.
    async fn recurring_services(
        &self,
        ctx: &Context<'_>,
        customer_id: ID,
    ) -> async_graphql::Result<Vec<GraphqlInvoicingRecurringService>> {
        let customer_id = parse_id(customer_id, "customerId")?;
        let services = services(ctx)?
            .service()
            .recurring_services(&self.team, customer_id)
            .await
            .map_err(graphql_error)?;
        Ok(services.into_iter().map(Into::into).collect())
    }

    /// One recurring service.
    async fn recurring_service(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<GraphqlInvoicingRecurringService> {
        let id = parse_id(id, "id")?;
        let service = services(ctx)?
            .service()
            .recurring_service(&self.team, id)
            .await
            .map_err(graphql_error)?;
        Ok(service.into())
    }

    /// A page of the team's invoices, newest issue date first. Issue dates
    /// are `YYYY-MM-DD`, both bounds inclusive.
    #[expect(clippy::too_many_arguments, reason = "one argument per filter")]
    async fn invoices(
        &self,
        ctx: &Context<'_>,
        customer_id: Option<ID>,
        status: Option<GraphqlInvoicingInvoiceStatus>,
        issued_from: Option<String>,
        issued_to: Option<String>,
        after: Option<String>,
        limit: Option<i32>,
    ) -> async_graphql::Result<GraphqlInvoicingInvoicePage> {
        let query = InvoiceQuery {
            customer_id: customer_id
                .map(|id| parse_id(id, "customerId"))
                .transpose()?,
            status: status.map(Into::into),
            issued_from: issued_from
                .map(|date| parse_date(&date, "issuedFrom"))
                .transpose()?,
            issued_to: issued_to
                .map(|date| parse_date(&date, "issuedTo"))
                .transpose()?,
            after: after.map(decode_invoice_cursor).transpose()?,
            limit: page_limit(limit)?,
        };
        let page = services(ctx)?
            .service()
            .invoices(&self.team, query)
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingInvoicePage {
            items: page
                .invoices
                .into_iter()
                .map(|invoice| GraphqlInvoicingInvoice {
                    team: Arc::clone(&self.team),
                    invoice,
                    lines: None,
                })
                .collect(),
            next_cursor: page.next.map(encode_invoice_cursor),
        })
    }

    /// One invoice.
    async fn invoice(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let id = parse_id(id, "id")?;
        let invoice = services(ctx)?
            .service()
            .invoice(&self.team, id)
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingInvoice {
            team: Arc::clone(&self.team),
            invoice,
            lines: None,
        })
    }

    /// The customer's (or site's) open monthly draft, dated the 1st of next
    /// month in the team's time zone; null until it exists.
    async fn open_draft(
        &self,
        ctx: &Context<'_>,
        customer_id: ID,
        site_id: Option<ID>,
    ) -> async_graphql::Result<Option<GraphqlInvoicingInvoice>> {
        let customer_id = parse_id(customer_id, "customerId")?;
        let site_id = site_id.map(|id| parse_id(id, "siteId")).transpose()?;
        let draft = services(ctx)?
            .service()
            .open_draft(&self.team, customer_id, site_id)
            .await
            .map_err(graphql_error)?;
        Ok(draft.map(|invoice| GraphqlInvoicingInvoice {
            team: Arc::clone(&self.team),
            invoice,
            lines: None,
        }))
    }
}

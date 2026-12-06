//! Output types. Money is in minor units of the team's currency, tax rates in
//! basis points. Xero mapping fields are stored but not exposed until the
//! Xero step.

use std::sync::Arc;

use async_graphql::{Context, Enum, ID, Object, SimpleObject};
use chrono::{DateTime, Utc};
use invoicing::domain::{
    auth::InvoicingTeamReceipt,
    models::{
        Customer, CustomerPrice, CustomerSite, CustomerStatus, InvoicingSettings, MemberAccess,
        Product, ProductKind, TaxRate,
    },
    pricing::{PriceSource, ResolvedPrice},
    service::ViewerAccess,
};

use crate::{context::InvoicingGraphqlContext, graphql_error};

/// The viewer's team's invoicing. Every field checks rollout and the
/// viewer's invoicing access; settings changes, tax rates and member access
/// need the team admin or owner role.
pub struct GraphqlInvoicing {
    pub(crate) team: Arc<InvoicingTeamReceipt>,
}

/// What the viewer may do in invoicing.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingAccess")]
pub struct GraphqlInvoicingAccess {
    /// Invoicing is rolled out to the viewer.
    pub available: bool,
    /// The viewer may use invoicing.
    pub has_access: bool,
    /// The viewer may change settings, tax rates and member access.
    pub is_admin: bool,
}

impl From<ViewerAccess> for GraphqlInvoicingAccess {
    fn from(access: ViewerAccess) -> Self {
        Self {
            available: access.available,
            has_access: access.has_access,
            is_admin: access.is_admin,
        }
    }
}

/// A team's invoicing settings.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingSettings")]
pub struct GraphqlInvoicingSettings {
    /// The team.
    pub team_id: ID,
    /// The team has switched invoicing on.
    pub enabled: bool,
    /// ISO 4217 currency code; null until chosen.
    pub currency: Option<String>,
    /// IANA time zone for invoice dates; null until chosen.
    pub time_zone: Option<String>,
    /// The rate products without their own use.
    pub default_tax_rate_id: Option<ID>,
    /// Text before invoice numbers.
    pub number_prefix: String,
    /// The number the next approved invoice takes.
    pub next_number: i64,
    /// Day of the month invoices are due, 1 to 28.
    pub due_day: u8,
    /// Name invoice emails are sent as.
    pub sender_name: Option<String>,
    /// Address invoice emails are sent from.
    pub sender_email: Option<String>,
    /// Address customers reply to.
    pub reply_to: Option<String>,
    /// Text above an invoice's lines.
    pub template_intro: Option<String>,
    /// Text at the foot of an invoice.
    pub template_footer: Option<String>,
    /// How to pay, printed on invoices.
    pub payment_details: Option<String>,
    /// Last save; null for defaults never saved.
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<InvoicingSettings> for GraphqlInvoicingSettings {
    fn from(settings: InvoicingSettings) -> Self {
        Self {
            team_id: ID(settings.team_id.to_string()),
            enabled: settings.enabled,
            currency: settings.currency.map(|code| code.as_str().to_owned()),
            time_zone: settings.time_zone.map(|zone| zone.name().to_owned()),
            default_tax_rate_id: settings.default_tax_rate_id.map(|id| ID(id.to_string())),
            number_prefix: settings.number_prefix,
            next_number: settings.next_number,
            due_day: settings.due_day.get(),
            sender_name: settings.sender_name,
            sender_email: settings.sender_email,
            reply_to: settings.reply_to,
            template_intro: settings.template_intro,
            template_footer: settings.template_footer,
            payment_details: settings.payment_details,
            updated_at: settings.updated_at,
        }
    }
}

/// A member's invoicing access.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingMemberAccess")]
pub struct GraphqlInvoicingMemberAccess {
    /// The member's user id.
    pub user_id: String,
    /// A team admin or owner, who always has access.
    pub is_admin: bool,
    /// The stored switch for members.
    pub invoicing_access: bool,
    /// Whether the member may use invoicing.
    pub has_access: bool,
}

impl From<MemberAccess> for GraphqlInvoicingMemberAccess {
    fn from(member: MemberAccess) -> Self {
        Self {
            has_access: member.has_access(),
            user_id: member.user_id,
            is_admin: member.is_admin,
            invoicing_access: member.invoicing_access,
        }
    }
}

/// A tax rate.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingTaxRate")]
pub struct GraphqlInvoicingTaxRate {
    /// Id.
    pub id: ID,
    /// Name, unique in the team.
    pub name: String,
    /// Rate in basis points: 1500 is 15%.
    pub rate_basis_points: u16,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl From<TaxRate> for GraphqlInvoicingTaxRate {
    fn from(rate: TaxRate) -> Self {
        Self {
            id: ID(rate.id.to_string()),
            name: rate.name,
            rate_basis_points: rate.rate_basis_points,
            updated_at: rate.updated_at,
        }
    }
}

/// What a product is.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingProductKind")]
pub enum GraphqlInvoicingProductKind {
    /// A service, one-off or recurring.
    Service,
    /// A physical item.
    Physical,
    /// A labour rate.
    Labour,
}

impl From<ProductKind> for GraphqlInvoicingProductKind {
    fn from(kind: ProductKind) -> Self {
        match kind {
            ProductKind::Service => Self::Service,
            ProductKind::Physical => Self::Physical,
            ProductKind::Labour => Self::Labour,
        }
    }
}

impl From<GraphqlInvoicingProductKind> for ProductKind {
    fn from(kind: GraphqlInvoicingProductKind) -> Self {
        match kind {
            GraphqlInvoicingProductKind::Service => Self::Service,
            GraphqlInvoicingProductKind::Physical => Self::Physical,
            GraphqlInvoicingProductKind::Labour => Self::Labour,
        }
    }
}

/// A catalogue product.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingProduct")]
pub struct GraphqlInvoicingProduct {
    /// Id.
    pub id: ID,
    /// Kind.
    pub kind: GraphqlInvoicingProductKind,
    /// Stock code, unique in the team ignoring case.
    pub sku: Option<String>,
    /// Name.
    pub name: String,
    /// Unit, such as "hour".
    pub unit: Option<String>,
    /// Price before tax, in minor units.
    pub default_price_minor: i64,
    /// Cost, in minor units.
    pub cost_minor: Option<i64>,
    /// Tax rate; null uses the team's default.
    pub tax_rate_id: Option<ID>,
    /// Default recurring interval in months: 1, 3 or 12.
    pub default_interval_months: Option<u8>,
    /// Recurring services bill in advance by default.
    pub default_bill_in_advance: bool,
    /// Stock is counted.
    pub stock_tracked: bool,
    /// Items carry serial numbers.
    pub serialised: bool,
    /// When archived; archived products leave pickers but keep history.
    pub archived_at: Option<DateTime<Utc>>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl From<Product> for GraphqlInvoicingProduct {
    fn from(product: Product) -> Self {
        Self {
            id: ID(product.id.to_string()),
            kind: product.kind.into(),
            sku: product.sku,
            name: product.name,
            unit: product.unit,
            default_price_minor: product.default_price_minor,
            cost_minor: product.cost_minor,
            tax_rate_id: product.tax_rate_id.map(|id| ID(id.to_string())),
            default_interval_months: product.default_interval_months,
            default_bill_in_advance: product.default_bill_in_advance,
            stock_tracked: product.stock_tracked,
            serialised: product.serialised,
            archived_at: product.archived_at,
            updated_at: product.updated_at,
        }
    }
}

/// A page of the catalogue by name.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingProductPage")]
pub struct GraphqlInvoicingProductPage {
    /// The products.
    pub items: Vec<GraphqlInvoicingProduct>,
    /// Pass as `after` for the next page; null on the last.
    pub next_cursor: Option<String>,
}

/// Whether a customer is billed.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingCustomerStatus")]
pub enum GraphqlInvoicingCustomerStatus {
    /// Billed.
    Active,
    /// Kept for history, not billed.
    Inactive,
}

impl From<CustomerStatus> for GraphqlInvoicingCustomerStatus {
    fn from(status: CustomerStatus) -> Self {
        match status {
            CustomerStatus::Active => Self::Active,
            CustomerStatus::Inactive => Self::Inactive,
        }
    }
}

impl From<GraphqlInvoicingCustomerStatus> for CustomerStatus {
    fn from(status: GraphqlInvoicingCustomerStatus) -> Self {
        match status {
            GraphqlInvoicingCustomerStatus::Active => Self::Active,
            GraphqlInvoicingCustomerStatus::Inactive => Self::Inactive,
        }
    }
}

/// A CRM company's billing profile. Its name and contacts come from the
/// company.
pub struct GraphqlInvoicingCustomer {
    pub(crate) team: Arc<InvoicingTeamReceipt>,
    pub(crate) customer: Customer,
}

/// A CRM company's billing profile. Its name and contacts come from the
/// company.
#[Object(name = "InvoicingCustomer")]
impl GraphqlInvoicingCustomer {
    /// Id.
    async fn id(&self) -> ID {
        ID(self.customer.id.to_string())
    }

    /// The CRM company billed.
    async fn company_id(&self) -> ID {
        ID(self.customer.company_id.to_string())
    }

    /// Invoice recipients.
    async fn billing_email_to(&self) -> &[String] {
        &self.customer.billing_email_to
    }

    /// Invoice copies.
    async fn billing_email_cc(&self) -> &[String] {
        &self.customer.billing_email_cc
    }

    /// Billing address.
    async fn billing_address(&self) -> Option<&str> {
        self.customer.billing_address.as_deref()
    }

    /// Tax number.
    async fn tax_number(&self) -> Option<&str> {
        self.customer.tax_number.as_deref()
    }

    /// Due day overriding the team's; null uses the team's.
    async fn due_day(&self) -> Option<u8> {
        self.customer.due_day.map(|day| day.get())
    }

    /// One invoice per site rather than one per customer.
    async fn invoice_per_site(&self) -> bool {
        self.customer.invoice_per_site
    }

    /// Whether the customer is billed.
    async fn status(&self) -> GraphqlInvoicingCustomerStatus {
        self.customer.status.into()
    }

    /// When billing was set up.
    async fn created_at(&self) -> DateTime<Utc> {
        self.customer.created_at
    }

    /// Last change.
    async fn updated_at(&self) -> DateTime<Utc> {
        self.customer.updated_at
    }

    /// The customer's sites by name.
    async fn sites(&self, ctx: &Context<'_>) -> async_graphql::Result<Vec<GraphqlInvoicingSite>> {
        let sites = ctx
            .data::<InvoicingGraphqlContext>()?
            .service()
            .sites(&self.team, self.customer.id)
            .await
            .map_err(graphql_error)?;
        Ok(sites.into_iter().map(Into::into).collect())
    }

    /// The customer's recurring services, oldest first.
    async fn recurring_services(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<crate::invoice_objects::GraphqlInvoicingRecurringService>> {
        let services = ctx
            .data::<InvoicingGraphqlContext>()?
            .service()
            .recurring_services(&self.team, self.customer.id)
            .await
            .map_err(graphql_error)?;
        Ok(services.into_iter().map(Into::into).collect())
    }

    /// The customer's own prices.
    async fn prices(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<GraphqlInvoicingCustomerPrice>> {
        let prices = ctx
            .data::<InvoicingGraphqlContext>()?
            .service()
            .customer_prices(&self.team, self.customer.id)
            .await
            .map_err(graphql_error)?;
        Ok(prices.into_iter().map(Into::into).collect())
    }
}

/// A page of customers, newest first.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingCustomerPage")]
pub struct GraphqlInvoicingCustomerPage {
    /// The customers.
    pub items: Vec<GraphqlInvoicingCustomer>,
    /// Pass as `after` for the next page; null on the last.
    pub next_cursor: Option<String>,
}

/// A customer's site.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingSite")]
pub struct GraphqlInvoicingSite {
    /// Id.
    pub id: ID,
    /// The customer.
    pub customer_id: ID,
    /// Name, unique per customer.
    pub name: String,
    /// Address.
    pub address: Option<String>,
    /// Recipients for this site's invoices; null uses the customer's.
    pub billing_email_to: Option<Vec<String>>,
    /// Copies for this site's invoices; null uses the customer's.
    pub billing_email_cc: Option<Vec<String>>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl From<CustomerSite> for GraphqlInvoicingSite {
    fn from(site: CustomerSite) -> Self {
        Self {
            id: ID(site.id.to_string()),
            customer_id: ID(site.customer_id.to_string()),
            name: site.name,
            address: site.address,
            billing_email_to: site.billing_email_to,
            billing_email_cc: site.billing_email_cc,
            updated_at: site.updated_at,
        }
    }
}

/// A customer's own price for a product.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingCustomerPrice")]
pub struct GraphqlInvoicingCustomerPrice {
    /// The customer.
    pub customer_id: ID,
    /// The product.
    pub product_id: ID,
    /// Price before tax, in minor units.
    pub price_minor: i64,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl From<CustomerPrice> for GraphqlInvoicingCustomerPrice {
    fn from(price: CustomerPrice) -> Self {
        Self {
            customer_id: ID(price.customer_id.to_string()),
            product_id: ID(price.product_id.to_string()),
            price_minor: price.price_minor,
            updated_at: price.updated_at,
        }
    }
}

/// Which level a resolved price came from.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingPriceSource")]
pub enum GraphqlInvoicingPriceSource {
    /// Typed on the line.
    Line,
    /// Set on the recurring service the line bills.
    RecurringService,
    /// The customer's own price.
    CustomerPrice,
    /// The product's default.
    ProductDefault,
}

impl From<PriceSource> for GraphqlInvoicingPriceSource {
    fn from(source: PriceSource) -> Self {
        match source {
            PriceSource::Line => Self::Line,
            PriceSource::RecurringService => Self::RecurringService,
            PriceSource::CustomerPrice => Self::CustomerPrice,
            PriceSource::ProductDefault => Self::ProductDefault,
        }
    }
}

/// The unit price a line would use.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingResolvedPrice")]
pub struct GraphqlInvoicingResolvedPrice {
    /// Unit price before tax, in minor units.
    pub unit_price_minor: i64,
    /// Where it came from.
    pub source: GraphqlInvoicingPriceSource,
}

impl From<ResolvedPrice> for GraphqlInvoicingResolvedPrice {
    fn from(price: ResolvedPrice) -> Self {
        Self {
            unit_price_minor: price.unit_price_minor,
            source: price.source.into(),
        }
    }
}

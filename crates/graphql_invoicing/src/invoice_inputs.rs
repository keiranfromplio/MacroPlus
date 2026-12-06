//! Inputs for recurring services and draft invoices. Dates are
//! `YYYY-MM-DD`; quantities are thousandths. In an update, an absent field
//! is left as it is and an explicit `null` clears a clearable one.

use async_graphql::{ID, InputObject, MaybeUndefined};
use chrono::NaiveDate;
use graphql_common::parse_id;
use invoicing::domain::{
    invoices::NewOneOffInvoice,
    models::{
        InvoiceHeaderPatch, LinePatch, NewInvoiceLine, NewRecurringService, Quantity,
        RecurringServicePatch,
    },
};

use crate::{
    bad_input, graphql_error,
    invoice_objects::{GraphqlInvoicingLineKind, GraphqlInvoicingRecurringStatus},
    tri,
};

/// A `YYYY-MM-DD` date.
pub(crate) fn parse_date(value: &str, field: &str) -> async_graphql::Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| bad_input(format!("{field} must be a YYYY-MM-DD date")))
}

fn quantity(thousandths: i64) -> async_graphql::Result<Quantity> {
    Quantity::from_thousandths(thousandths).map_err(graphql_error)
}

fn optional_id(value: Option<ID>, field: &str) -> async_graphql::Result<Option<uuid::Uuid>> {
    value.map(|id| parse_id(id, field)).transpose()
}

fn clearable_id(
    value: MaybeUndefined<ID>,
    field: &str,
) -> async_graphql::Result<Option<Option<uuid::Uuid>>> {
    tri(value)
        .map(|id| id.map(|id| parse_id(id, field)).transpose())
        .transpose()
}

/// A recurring service to add.
#[derive(InputObject)]
pub struct CreateInvoicingRecurringServiceInput {
    /// The customer.
    pub customer_id: ID,
    /// The site; absent for the customer as a whole.
    pub site_id: Option<ID>,
    /// The product billed.
    pub product_id: ID,
    /// The line's text; absent uses the product's name.
    pub description: Option<String>,
    /// Quantity in thousandths.
    #[graphql(default = 1000)]
    pub quantity_milli: i64,
    /// A price for this service; absent uses the customer's or product's.
    pub price_override_minor: Option<i64>,
    /// 1, 3 or 12; absent uses the product's default, else monthly.
    pub interval_months: Option<u8>,
    /// Bill in advance; absent uses the product's default.
    pub bill_in_advance: Option<bool>,
    /// First billing date.
    pub start_date: String,
    /// Last day of service.
    pub end_date: Option<String>,
}

impl CreateInvoicingRecurringServiceInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<NewRecurringService> {
        Ok(NewRecurringService {
            customer_id: parse_id(self.customer_id, "customerId")?,
            site_id: optional_id(self.site_id, "siteId")?,
            product_id: parse_id(self.product_id, "productId")?,
            description: self.description,
            quantity: quantity(self.quantity_milli)?,
            price_override_minor: self.price_override_minor,
            interval_months: self.interval_months,
            bill_in_advance: self.bill_in_advance,
            start_date: parse_date(&self.start_date, "startDate")?,
            end_date: self
                .end_date
                .map(|date| parse_date(&date, "endDate"))
                .transpose()?,
        })
    }
}

/// A change to a recurring service; the open draft follows it.
#[derive(InputObject)]
pub struct UpdateInvoicingRecurringServiceInput {
    /// The site; null for the customer as a whole.
    #[graphql(default)]
    pub site_id: MaybeUndefined<ID>,
    /// The line's text; null uses the product's name.
    #[graphql(default)]
    pub description: MaybeUndefined<String>,
    /// Quantity in thousandths.
    pub quantity_milli: Option<i64>,
    /// A price for this service; null uses the customer's or product's.
    #[graphql(default)]
    pub price_override_minor: MaybeUndefined<i64>,
    /// 1, 3 or 12.
    pub interval_months: Option<u8>,
    /// Bill in advance.
    pub bill_in_advance: Option<bool>,
    /// First billing date.
    pub start_date: Option<String>,
    /// Last day of service; null continues it. Its final period still bills.
    #[graphql(default)]
    pub end_date: MaybeUndefined<String>,
    /// Active or paused.
    pub status: Option<GraphqlInvoicingRecurringStatus>,
}

impl UpdateInvoicingRecurringServiceInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<RecurringServicePatch> {
        Ok(RecurringServicePatch {
            site_id: clearable_id(self.site_id, "siteId")?,
            description: tri(self.description),
            quantity: self.quantity_milli.map(quantity).transpose()?,
            price_override_minor: tri(self.price_override_minor),
            interval_months: self.interval_months,
            bill_in_advance: self.bill_in_advance,
            start_date: self
                .start_date
                .map(|date| parse_date(&date, "startDate"))
                .transpose()?,
            end_date: tri(self.end_date)
                .map(|date| date.map(|date| parse_date(&date, "endDate")).transpose())
                .transpose()?,
            status: self.status.map(Into::into),
        })
    }
}

/// A one-off draft with any dates.
#[derive(InputObject)]
pub struct CreateInvoicingOneOffInvoiceInput {
    /// The customer.
    pub customer_id: ID,
    /// The site, for a customer billed per site.
    pub site_id: Option<ID>,
    /// Issue date.
    pub issue_date: String,
    /// Due date; absent uses the due day on or after the issue date.
    pub due_date: Option<String>,
}

impl CreateInvoicingOneOffInvoiceInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<NewOneOffInvoice> {
        Ok(NewOneOffInvoice {
            customer_id: parse_id(self.customer_id, "customerId")?,
            site_id: optional_id(self.site_id, "siteId")?,
            issue_date: parse_date(&self.issue_date, "issueDate")?,
            due_date: self
                .due_date
                .map(|date| parse_date(&date, "dueDate"))
                .transpose()?,
        })
    }
}

/// A change to a draft's header. A monthly draft changes only its due date.
#[derive(InputObject)]
pub struct UpdateInvoicingInvoiceHeaderInput {
    /// The site; null bills the customer as a whole.
    #[graphql(default)]
    pub site_id: MaybeUndefined<ID>,
    /// Issue date.
    pub issue_date: Option<String>,
    /// Due date.
    pub due_date: Option<String>,
}

impl UpdateInvoicingInvoiceHeaderInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<InvoiceHeaderPatch> {
        Ok(InvoiceHeaderPatch {
            site_id: clearable_id(self.site_id, "siteId")?,
            issue_date: self
                .issue_date
                .map(|date| parse_date(&date, "issueDate"))
                .transpose()?,
            due_date: self
                .due_date
                .map(|date| parse_date(&date, "dueDate"))
                .transpose()?,
        })
    }
}

/// A product, labour or text line to add.
#[derive(InputObject)]
pub struct AddInvoicingInvoiceLineInput {
    /// Product, labour or text; recurring lines come from services.
    pub kind: GraphqlInvoicingLineKind,
    /// The product; required on a product line.
    pub product_id: Option<ID>,
    /// Text; absent uses the product's name.
    pub description: Option<String>,
    /// Quantity in thousandths; absent is one. Not on a text line.
    pub quantity_milli: Option<i64>,
    /// Unit price; absent resolves from the customer's and product's prices.
    pub unit_price_minor: Option<i64>,
    /// Tax rate; absent uses the product's, else the team's default.
    pub tax_rate_id: Option<ID>,
    /// The site, on an invoice for the whole customer.
    pub site_id: Option<ID>,
    /// Zero-based place among the lines; absent appends.
    pub index: Option<u16>,
}

impl AddInvoicingInvoiceLineInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<NewInvoiceLine> {
        Ok(NewInvoiceLine {
            kind: self.kind.into(),
            product_id: optional_id(self.product_id, "productId")?,
            description: self.description,
            quantity: self.quantity_milli.map(quantity).transpose()?,
            unit_price_minor: self.unit_price_minor,
            tax_rate_id: optional_id(self.tax_rate_id, "taxRateId")?,
            site_id: optional_id(self.site_id, "siteId")?,
            index: self.index,
        })
    }
}

/// A change to a line; changing a recurring line marks it hand-edited.
#[derive(InputObject)]
pub struct UpdateInvoicingInvoiceLineInput {
    /// Text.
    pub description: Option<String>,
    /// Quantity in thousandths.
    pub quantity_milli: Option<i64>,
    /// Unit price; null resolves it again.
    #[graphql(default)]
    pub unit_price_minor: MaybeUndefined<i64>,
    /// Tax rate; null uses the product's, else the team's default.
    #[graphql(default)]
    pub tax_rate_id: MaybeUndefined<ID>,
    /// Site label.
    #[graphql(default)]
    pub site_id: MaybeUndefined<ID>,
}

impl UpdateInvoicingInvoiceLineInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<LinePatch> {
        Ok(LinePatch {
            description: self.description,
            quantity: self.quantity_milli.map(quantity).transpose()?,
            unit_price_minor: tri(self.unit_price_minor),
            tax_rate_id: clearable_id(self.tax_rate_id, "taxRateId")?,
            site_id: clearable_id(self.site_id, "siteId")?,
        })
    }
}

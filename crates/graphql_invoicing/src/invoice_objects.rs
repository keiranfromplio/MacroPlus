//! Output types for recurring services and draft invoices. Dates are
//! `YYYY-MM-DD` strings in the team's time zone, quantities are thousandths,
//! money is minor units of the invoice's currency.

use std::sync::Arc;

use async_graphql::{Context, Enum, ID, Object, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use invoicing::domain::{
    auth::InvoicingTeamReceipt,
    models::{
        Invoice, InvoiceEvent, InvoiceEventKind, InvoiceLine, InvoiceStatus, LineKind,
        RecurringService, RecurringStatus,
    },
};

use crate::{context::InvoicingGraphqlContext, graphql_error};

/// A date as the API sends it.
pub(crate) fn iso_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn id(value: uuid::Uuid) -> ID {
    ID(value.to_string())
}

/// Whether a recurring service bills.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingRecurringStatus")]
pub enum GraphqlInvoicingRecurringStatus {
    /// Bills on schedule.
    Active,
    /// Kept but not billed.
    Paused,
}

impl From<RecurringStatus> for GraphqlInvoicingRecurringStatus {
    fn from(status: RecurringStatus) -> Self {
        match status {
            RecurringStatus::Active => Self::Active,
            RecurringStatus::Paused => Self::Paused,
        }
    }
}

impl From<GraphqlInvoicingRecurringStatus> for RecurringStatus {
    fn from(status: GraphqlInvoicingRecurringStatus) -> Self {
        match status {
            GraphqlInvoicingRecurringStatus::Active => Self::Active,
            GraphqlInvoicingRecurringStatus::Paused => Self::Paused,
        }
    }
}

/// Something a customer pays for on a schedule.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingRecurringService")]
pub struct GraphqlInvoicingRecurringService {
    /// Id.
    pub id: ID,
    /// The customer.
    pub customer_id: ID,
    /// The site it is for; null for the customer as a whole.
    pub site_id: Option<ID>,
    /// The product billed.
    pub product_id: ID,
    /// The line's text; null uses the product's name.
    pub description: Option<String>,
    /// Quantity in thousandths.
    pub quantity_milli: i64,
    /// A price set on the service; null uses the customer's or product's.
    pub price_override_minor: Option<i64>,
    /// 1, 3 or 12.
    pub interval_months: u8,
    /// Bills at the start of each period instead of its end.
    pub bill_in_advance: bool,
    /// First billing date; a mid-month start counts from the next 1st.
    pub start_date: String,
    /// Last day of service; null while it continues.
    pub end_date: Option<String>,
    /// Active or paused.
    pub status: GraphqlInvoicingRecurringStatus,
    /// Created.
    pub created_at: DateTime<Utc>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl From<RecurringService> for GraphqlInvoicingRecurringService {
    fn from(service: RecurringService) -> Self {
        Self {
            id: id(service.id),
            customer_id: id(service.customer_id),
            site_id: service.site_id.map(id),
            product_id: id(service.product_id),
            description: service.description,
            quantity_milli: service.quantity.thousandths(),
            price_override_minor: service.price_override_minor,
            interval_months: service.interval.months(),
            bill_in_advance: service.bill_in_advance,
            start_date: iso_date(service.start_date),
            end_date: service.end_date.map(iso_date),
            status: service.status.into(),
            created_at: service.created_at,
            updated_at: service.updated_at,
        }
    }
}

/// Where an invoice is in its life. Step 2 makes only drafts.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingInvoiceStatus")]
pub enum GraphqlInvoicingInvoiceStatus {
    /// Editable.
    Draft,
    /// Numbered and frozen.
    Approved,
    /// Sent to the customer.
    Sent,
    /// Partly paid.
    PartPaid,
    /// Paid.
    Paid,
    /// Cancelled.
    Void,
}

impl From<InvoiceStatus> for GraphqlInvoicingInvoiceStatus {
    fn from(status: InvoiceStatus) -> Self {
        match status {
            InvoiceStatus::Draft => Self::Draft,
            InvoiceStatus::Approved => Self::Approved,
            InvoiceStatus::Sent => Self::Sent,
            InvoiceStatus::PartPaid => Self::PartPaid,
            InvoiceStatus::Paid => Self::Paid,
            InvoiceStatus::Void => Self::Void,
        }
    }
}

impl From<GraphqlInvoicingInvoiceStatus> for InvoiceStatus {
    fn from(status: GraphqlInvoicingInvoiceStatus) -> Self {
        match status {
            GraphqlInvoicingInvoiceStatus::Draft => Self::Draft,
            GraphqlInvoicingInvoiceStatus::Approved => Self::Approved,
            GraphqlInvoicingInvoiceStatus::Sent => Self::Sent,
            GraphqlInvoicingInvoiceStatus::PartPaid => Self::PartPaid,
            GraphqlInvoicingInvoiceStatus::Paid => Self::Paid,
            GraphqlInvoicingInvoiceStatus::Void => Self::Void,
        }
    }
}

/// What a line is.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingLineKind")]
pub enum GraphqlInvoicingLineKind {
    /// From a recurring service; only the drafting adds these.
    Recurring,
    /// A product.
    Product,
    /// Labour.
    Labour,
    /// Text without amounts.
    Text,
}

impl From<LineKind> for GraphqlInvoicingLineKind {
    fn from(kind: LineKind) -> Self {
        match kind {
            LineKind::Recurring => Self::Recurring,
            LineKind::Product => Self::Product,
            LineKind::Labour => Self::Labour,
            LineKind::Text => Self::Text,
        }
    }
}

impl From<GraphqlInvoicingLineKind> for LineKind {
    fn from(kind: GraphqlInvoicingLineKind) -> Self {
        match kind {
            GraphqlInvoicingLineKind::Recurring => Self::Recurring,
            GraphqlInvoicingLineKind::Product => Self::Product,
            GraphqlInvoicingLineKind::Labour => Self::Labour,
            GraphqlInvoicingLineKind::Text => Self::Text,
        }
    }
}

/// A line on an invoice.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingInvoiceLine")]
pub struct GraphqlInvoicingInvoiceLine {
    /// Id.
    pub id: ID,
    /// Order on the invoice, ascending.
    pub position: i32,
    /// Kind.
    pub kind: GraphqlInvoicingLineKind,
    /// The site it is for.
    pub site_id: Option<ID>,
    /// The recurring service, on a recurring line.
    pub recurring_service_id: Option<ID>,
    /// First day billed, on a recurring line.
    pub period_start: Option<String>,
    /// Last day billed, on a recurring line.
    pub period_end: Option<String>,
    /// The product.
    pub product_id: Option<ID>,
    /// Text.
    pub description: String,
    /// Quantity in thousandths; null on a text line.
    pub quantity_milli: Option<i64>,
    /// Unit price before tax; null on a text line.
    pub unit_price_minor: Option<i64>,
    /// Tax rate; null for none.
    pub tax_rate_id: Option<ID>,
    /// The rate's basis points as applied.
    pub tax_basis_points: Option<u16>,
    /// Quantity times price, rounded per line.
    pub subtotal_minor: i64,
    /// Tax on this line, rounded per line.
    pub tax_minor: i64,
    /// Subtotal plus tax.
    pub total_minor: i64,
    /// A person edited this recurring line, so it no longer follows its
    /// service.
    pub hand_edited: bool,
    /// The task it bills; not used yet.
    pub task_id: Option<ID>,
}

impl From<InvoiceLine> for GraphqlInvoicingInvoiceLine {
    fn from(line: InvoiceLine) -> Self {
        let amounts = line.amounts().unwrap_or_default();
        Self {
            id: id(line.id),
            position: line.position,
            kind: line.kind.into(),
            site_id: line.site_id.map(id),
            recurring_service_id: line.recurring_service_id.map(id),
            period_start: line.period.map(|period| iso_date(period.start)),
            period_end: line.period.map(|period| iso_date(period.end)),
            product_id: line.product_id.map(id),
            description: line.description,
            quantity_milli: line.charge.map(|charge| charge.quantity.thousandths()),
            unit_price_minor: line.charge.map(|charge| charge.unit_price_minor),
            tax_rate_id: line.charge.and_then(|charge| charge.tax_rate_id).map(id),
            tax_basis_points: line.charge.and_then(|charge| charge.tax_basis_points),
            subtotal_minor: amounts.subtotal_minor,
            tax_minor: amounts.tax_minor,
            total_minor: amounts.subtotal_minor + amounts.tax_minor,
            hand_edited: line.hand_edited,
            task_id: line.task_id.map(id),
        }
    }
}

/// What happened to an invoice.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
#[graphql(name = "InvoicingInvoiceEventKind")]
pub enum GraphqlInvoicingInvoiceEventKind {
    /// Created.
    Drafted,
    /// Recurring lines followed their services.
    RecurringSynced,
    /// Header changed.
    HeaderEdited,
    /// A line added.
    LineAdded,
    /// A line changed.
    LineUpdated,
    /// A line removed.
    LineRemoved,
    /// Lines reordered.
    LinesReordered,
    /// A recurring line reset to its service.
    LineReset,
    /// The draft deleted.
    Deleted,
}

impl From<InvoiceEventKind> for GraphqlInvoicingInvoiceEventKind {
    fn from(kind: InvoiceEventKind) -> Self {
        match kind {
            InvoiceEventKind::Drafted => Self::Drafted,
            InvoiceEventKind::RecurringSynced => Self::RecurringSynced,
            InvoiceEventKind::HeaderEdited => Self::HeaderEdited,
            InvoiceEventKind::LineAdded => Self::LineAdded,
            InvoiceEventKind::LineUpdated => Self::LineUpdated,
            InvoiceEventKind::LineRemoved => Self::LineRemoved,
            InvoiceEventKind::LinesReordered => Self::LinesReordered,
            InvoiceEventKind::LineReset => Self::LineReset,
            InvoiceEventKind::Deleted => Self::Deleted,
        }
    }
}

/// One entry in an invoice's audit trail.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingInvoiceEvent")]
pub struct GraphqlInvoicingInvoiceEvent {
    /// Id.
    pub id: ID,
    /// What happened.
    pub kind: GraphqlInvoicingInvoiceEventKind,
    /// Who did it; null for the daily drafting job.
    pub actor_user_id: Option<String>,
    /// The line it concerned.
    pub line_id: Option<ID>,
    /// The invoice's version after it.
    pub row_version: i64,
    /// When.
    pub created_at: DateTime<Utc>,
}

impl From<InvoiceEvent> for GraphqlInvoicingInvoiceEvent {
    fn from(event: InvoiceEvent) -> Self {
        Self {
            id: id(event.id),
            kind: event.kind.into(),
            actor_user_id: event.actor_user_id,
            line_id: event.line_id.map(id),
            row_version: event.row_version,
            created_at: event.created_at,
        }
    }
}

/// An invoice. Mutations return it with its lines loaded.
pub struct GraphqlInvoicingInvoice {
    pub(crate) team: Arc<InvoicingTeamReceipt>,
    pub(crate) invoice: Invoice,
    pub(crate) lines: Option<Vec<InvoiceLine>>,
}

/// An invoice.
#[Object(name = "InvoicingInvoice")]
impl GraphqlInvoicingInvoice {
    /// Id.
    async fn id(&self) -> ID {
        id(self.invoice.id)
    }

    /// The customer billed.
    async fn customer_id(&self) -> ID {
        id(self.invoice.customer_id)
    }

    /// The site, for a customer billed per site.
    async fn site_id(&self) -> Option<ID> {
        self.invoice.site_id.map(id)
    }

    /// Where it is in its life.
    async fn status(&self) -> GraphqlInvoicingInvoiceStatus {
        self.invoice.status.into()
    }

    /// Made by a person with its own date, not the month's open draft.
    async fn one_off(&self) -> bool {
        self.invoice.one_off
    }

    /// Issue date.
    async fn issue_date(&self) -> String {
        iso_date(self.invoice.issue_date)
    }

    /// Due date.
    async fn due_date(&self) -> String {
        iso_date(self.invoice.due_date)
    }

    /// ISO 4217 code of every amount.
    async fn currency(&self) -> &str {
        self.invoice.currency.as_str()
    }

    /// Sum of line subtotals.
    async fn subtotal_minor(&self) -> i64 {
        self.invoice.totals.subtotal_minor
    }

    /// Sum of line taxes.
    async fn tax_minor(&self) -> i64 {
        self.invoice.totals.tax_minor
    }

    /// Subtotal plus tax.
    async fn total_minor(&self) -> i64 {
        self.invoice.totals.total_minor
    }

    /// Every edit names this; a stale one is refused with `CONFLICT`.
    async fn row_version(&self) -> i64 {
        self.invoice.row_version
    }

    /// Created.
    async fn created_at(&self) -> DateTime<Utc> {
        self.invoice.created_at
    }

    /// Last change.
    async fn updated_at(&self) -> DateTime<Utc> {
        self.invoice.updated_at
    }

    /// The lines in order.
    async fn lines(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<GraphqlInvoicingInvoiceLine>> {
        let lines = match &self.lines {
            Some(lines) => lines.clone(),
            None => ctx
                .data::<InvoicingGraphqlContext>()?
                .service()
                .invoice_lines(&self.team, self.invoice.id)
                .await
                .map_err(graphql_error)?,
        };
        Ok(lines.into_iter().map(Into::into).collect())
    }

    /// The audit trail, newest first.
    async fn events(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<GraphqlInvoicingInvoiceEvent>> {
        let events = ctx
            .data::<InvoicingGraphqlContext>()?
            .service()
            .invoice_events(&self.team, self.invoice.id)
            .await
            .map_err(graphql_error)?;
        Ok(events.into_iter().map(Into::into).collect())
    }
}

/// A page of invoices, newest issue date first.
#[derive(SimpleObject)]
#[graphql(name = "InvoicingInvoicePage")]
pub struct GraphqlInvoicingInvoicePage {
    /// The invoices.
    pub items: Vec<GraphqlInvoicingInvoice>,
    /// Pass as `after` for the next page; null on the last.
    pub next_cursor: Option<String>,
}

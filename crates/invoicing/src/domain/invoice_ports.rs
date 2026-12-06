//! What invoices, recurring services and the drafting job need from storage
//! and from the drafting queue.
//!
//! Changes to invoices run in one transaction ([`InvoiceStore`]): the domain
//! locks what it changes, reads what it needs, decides, writes, and commits,
//! so a recurring service change and the open draft it touches commit
//! together. Dropping a store without committing rolls it back.

use std::future::Future;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::{
    Customer, CustomerPrice, CustomerSite, Invoice, InvoiceEvent, InvoiceLine, InvoicePage,
    InvoiceQuery, InvoicingError, Product, RecurringService,
};

/// A recurring service's period already on some invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BilledPeriod {
    /// The service.
    pub recurring_service_id: Uuid,
    /// The period's first day.
    pub period_start: NaiveDate,
    /// The invoice it is on.
    pub invoice_id: Uuid,
}

/// Invoice storage: reads outside a transaction, and [`Self::begin`] for
/// changes. Every read is scoped by team; another team's row reads as
/// missing.
pub trait InvoiceRepository: Send + Sync + 'static {
    /// One change's transaction.
    type Store: InvoiceStore;

    /// Start a transaction.
    fn begin(&self) -> impl Future<Output = Result<Self::Store, InvoicingError>> + Send;

    /// A page of invoices, newest issue date first.
    fn invoices(
        &self,
        team_id: Uuid,
        query: &InvoiceQuery,
    ) -> impl Future<Output = Result<InvoicePage, InvoicingError>> + Send;

    /// One invoice.
    fn invoice(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<Invoice>, InvoicingError>> + Send;

    /// The monthly draft of a customer (and site) for an issue date.
    fn open_draft(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        site_id: Option<Uuid>,
        issue_date: NaiveDate,
    ) -> impl Future<Output = Result<Option<Invoice>, InvoicingError>> + Send;

    /// An invoice's lines by position, at most `limit`.
    fn invoice_lines(
        &self,
        team_id: Uuid,
        invoice_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<InvoiceLine>, InvoicingError>> + Send;

    /// An invoice's audit trail, newest first, at most `limit`.
    fn invoice_events(
        &self,
        team_id: Uuid,
        invoice_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<InvoiceEvent>, InvoicingError>> + Send;

    /// A customer's recurring services, oldest first, at most `limit`.
    fn recurring_services(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<RecurringService>, InvoicingError>> + Send;

    /// One recurring service.
    fn recurring_service(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<RecurringService>, InvoicingError>> + Send;

    /// Teams with invoicing switched on, by id after `after`, at most `limit`.
    fn drafting_teams(
        &self,
        after: Option<Uuid>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<Uuid>, InvoicingError>> + Send;

    /// A team's billed customers with an active recurring service, by id
    /// after `after`, at most `limit`.
    fn drafting_customers(
        &self,
        team_id: Uuid,
        after: Option<Uuid>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<Uuid>, InvoicingError>> + Send;
}

/// One transaction over invoicing storage. Lock methods hold the row until
/// commit; writes refuse what the schema refuses as
/// [`InvoicingError::Conflict`] or [`InvoicingError::NotFound`].
pub trait InvoiceStore: Send {
    /// Lock a customer: every drafting change for one customer goes through
    /// this lock, so two never interleave.
    fn lock_customer(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
    ) -> impl Future<Output = Result<Option<Customer>, InvoicingError>> + Send;

    /// A customer's recurring services, oldest first, at most `limit`.
    fn customer_services(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<RecurringService>, InvoicingError>> + Send;

    /// Store a new recurring service.
    fn insert_service(
        &mut self,
        service: &RecurringService,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// Store a changed recurring service.
    fn update_service(
        &mut self,
        service: &RecurringService,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// Delete a recurring service; a conflict while a line still names it.
    fn delete_service(
        &mut self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// The team's products among `ids`.
    fn products(
        &mut self,
        team_id: Uuid,
        ids: &[Uuid],
    ) -> impl Future<Output = Result<Vec<Product>, InvoicingError>> + Send;

    /// A customer's own prices for `product_ids`.
    fn customer_prices(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
        product_ids: &[Uuid],
    ) -> impl Future<Output = Result<Vec<CustomerPrice>, InvoicingError>> + Send;

    /// One site.
    fn site(
        &mut self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<CustomerSite>, InvoicingError>> + Send;

    /// Lock an invoice.
    fn lock_invoice(
        &mut self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<Invoice>, InvoicingError>> + Send;

    /// Lock a customer's monthly drafts (every site) for an issue date.
    fn lock_open_drafts(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
        issue_date: NaiveDate,
    ) -> impl Future<Output = Result<Vec<Invoice>, InvoicingError>> + Send;

    /// An invoice's lines by position, at most `limit`.
    fn lines(
        &mut self,
        team_id: Uuid,
        invoice_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<InvoiceLine>, InvoicingError>> + Send;

    /// Which of `service_ids`' periods starting on one of `period_starts`
    /// are on an invoice already.
    fn billed_periods(
        &mut self,
        team_id: Uuid,
        service_ids: &[Uuid],
        period_starts: &[NaiveDate],
    ) -> impl Future<Output = Result<Vec<BilledPeriod>, InvoicingError>> + Send;

    /// Store a new invoice with its lines.
    fn insert_invoice(
        &mut self,
        invoice: &Invoice,
        lines: &[InvoiceLine],
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// Store a changed invoice: its header if it is still at
    /// `previous_version` (a conflict otherwise), the lines in `after` that
    /// differ from `before`, and the removal of lines in `before` that are
    /// not in `after`.
    fn save_invoice(
        &mut self,
        previous_version: i64,
        invoice: &Invoice,
        before: &[InvoiceLine],
        after: &[InvoiceLine],
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// Delete an invoice and its lines.
    fn delete_invoice(
        &mut self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// Append to the audit trail.
    fn insert_event(
        &mut self,
        event: &InvoiceEvent,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// Commit everything.
    fn commit(self) -> impl Future<Output = Result<(), InvoicingError>> + Send;
}

/// One message on the drafting queue: the daily tick, or one team or one
/// customer it fanned out to. The tick's literal payload is
/// `{"operation":"sweep"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftingMessage {
    /// What the receiving worker does.
    pub operation: DraftingOperation,
}

/// The work on the drafting queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftingOperation {
    /// Fan out one message per team with invoicing on.
    Sweep,
    /// Fan out one message per customer of the team with recurring services.
    #[serde(rename_all = "camelCase")]
    Team {
        /// The team.
        team_id: Uuid,
    },
    /// Make sure the customer's open drafts exist and hold their due lines.
    #[serde(rename_all = "camelCase")]
    Customer {
        /// The team.
        team_id: Uuid,
        /// The customer.
        customer_id: Uuid,
    },
}

/// Publishes fan-out messages on the drafting queue.
pub trait DraftingPublisher: Send + Sync + 'static {
    /// Publish all of `messages`, or fail.
    fn publish(
        &self,
        messages: &[DraftingMessage],
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;
}

/// A message as the queue delivered it.
#[derive(Debug, Clone)]
pub struct RawDraftingMessage {
    /// The serialized [`DraftingMessage`].
    pub body: String,
    /// Acknowledges the message.
    pub receipt_handle: String,
}

/// The drafting queue the worker polls.
pub trait DraftingQueue: DraftingPublisher {
    /// Long-poll for work.
    fn receive(
        &self,
    ) -> impl Future<Output = Result<Vec<RawDraftingMessage>, InvoicingError>> + Send;

    /// Acknowledge a handled message.
    fn delete(
        &self,
        receipt_handle: &str,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;
}

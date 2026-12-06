//! The daily drafting job: make sure every customer with recurring services
//! has its open drafts with every line due on them.
//!
//! A daily tick sweeps the teams with invoicing on and fans out one message
//! per team; each team message fans out one message per customer with an
//! active recurring service; each customer message drafts that customer in
//! its own transaction. Every step is safe to repeat, and one customer that
//! fails is retried on its own without holding up the rest. The job runs
//! every day, not only on the 1st, so a missed day heals itself.
//!
//! The job acts for no person, so it never passes the per-person rollout
//! gate; it only drafts for teams that switched invoicing on in settings,
//! which needs a person with the rollout first.

use std::future::Future;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::{
    invoice_ports::{
        DraftingMessage, DraftingOperation, DraftingPublisher, InvoiceRepository, InvoiceStore,
    },
    invoices::{SyncRequest, SyncSummary, drafting_settings, sync_open_drafts, tax_rates},
    models::{CustomerStatus, InvoicingError},
    ports::InvoicingRepository,
};

/// Teams or customers read and published per page.
const FAN_OUT_PAGE: i64 = 500;

/// What drafting one customer did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomerDrafting {
    /// The drafts were brought up to date.
    Synced(SyncSummary),
    /// Invoicing is off for the team, or the customer is gone or not billed.
    Skipped,
}

/// The drafting job's three steps, one per queue message kind.
pub trait DraftingJob: Send + Sync + 'static {
    /// Fan out one message per team with invoicing on; the number sent.
    fn sweep(&self) -> impl Future<Output = Result<usize, InvoicingError>> + Send;

    /// Fan out one message per customer of the team with an active recurring
    /// service; the number sent.
    fn ensure_drafts_for_team(
        &self,
        team_id: Uuid,
    ) -> impl Future<Output = Result<usize, InvoicingError>> + Send;

    /// Make the customer's open drafts exist and hold every line due on them.
    fn ensure_drafts_for_customer(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
    ) -> impl Future<Output = Result<CustomerDrafting, InvoicingError>> + Send;
}

/// [`DraftingJob`] over invoicing storage and the drafting queue.
pub struct DraftingJobService<R, P> {
    repo: R,
    publisher: P,
}

impl<R, P> DraftingJobService<R, P> {
    /// Compose the job.
    pub fn new(repo: R, publisher: P) -> Self {
        Self { repo, publisher }
    }
}

fn record_count(name: &'static str, count: usize) {
    tracing::Span::current().record(name, i64::try_from(count).unwrap_or(i64::MAX));
}

impl<R, P> DraftingJob for DraftingJobService<R, P>
where
    R: InvoicingRepository + InvoiceRepository,
    P: DraftingPublisher,
{
    #[tracing::instrument(name = "invoicing.drafting.sweep", skip_all, fields(teams = tracing::field::Empty), err)]
    async fn sweep(&self) -> Result<usize, InvoicingError> {
        let mut after = None;
        let mut sent = 0;
        loop {
            let teams = self.repo.drafting_teams(after, FAN_OUT_PAGE).await?;
            let messages: Vec<DraftingMessage> = teams
                .iter()
                .map(|team_id| DraftingMessage {
                    operation: DraftingOperation::Team { team_id: *team_id },
                })
                .collect();
            self.publisher.publish(&messages).await?;
            sent += messages.len();
            after = teams.last().copied();
            if i64::try_from(teams.len()).unwrap_or(i64::MAX) < FAN_OUT_PAGE {
                break;
            }
        }
        record_count("teams", sent);
        Ok(sent)
    }

    #[tracing::instrument(name = "invoicing.drafting.team", skip_all, fields(team_id = %team_id, customers = tracing::field::Empty), err)]
    async fn ensure_drafts_for_team(&self, team_id: Uuid) -> Result<usize, InvoicingError> {
        let mut after = None;
        let mut sent = 0;
        loop {
            let customers = self
                .repo
                .drafting_customers(team_id, after, FAN_OUT_PAGE)
                .await?;
            let messages: Vec<DraftingMessage> = customers
                .iter()
                .map(|customer_id| DraftingMessage {
                    operation: DraftingOperation::Customer {
                        team_id,
                        customer_id: *customer_id,
                    },
                })
                .collect();
            self.publisher.publish(&messages).await?;
            sent += messages.len();
            after = customers.last().copied();
            if i64::try_from(customers.len()).unwrap_or(i64::MAX) < FAN_OUT_PAGE {
                break;
            }
        }
        record_count("customers", sent);
        Ok(sent)
    }

    #[tracing::instrument(
        name = "invoicing.drafting.customer",
        skip_all,
        fields(
            team_id = %team_id,
            customer_id = %customer_id,
            drafts_created = tracing::field::Empty,
            drafts_changed = tracing::field::Empty,
            lines_changed = tracing::field::Empty,
        ),
        err
    )]
    async fn ensure_drafts_for_customer(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
    ) -> Result<CustomerDrafting, InvoicingError> {
        let Some(settings) = drafting_settings(&self.repo, team_id).await? else {
            return Ok(CustomerDrafting::Skipped);
        };
        let rates = tax_rates(&self.repo, team_id).await?;
        let mut store = self.repo.begin().await?;
        let Some(customer) = store.lock_customer(team_id, customer_id).await? else {
            return Ok(CustomerDrafting::Skipped);
        };
        if customer.status != CustomerStatus::Active {
            return Ok(CustomerDrafting::Skipped);
        }
        let summary = sync_open_drafts(
            &mut store,
            SyncRequest {
                customer: &customer,
                settings: &settings,
                tax_rates: rates,
                actor: None,
                removed_service: None,
                required_sites: &[],
                now: Utc::now(),
            },
        )
        .await?;
        store.commit().await?;
        record_count("drafts_created", summary.drafts_created);
        record_count("drafts_changed", summary.drafts_changed);
        record_count("lines_changed", summary.lines_changed);
        Ok(CustomerDrafting::Synced(summary))
    }
}

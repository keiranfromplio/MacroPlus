//! Queue worker driving the daily drafting job.
//!
//! Every message is the daily tick, one team, or one customer. The worker
//! tells them apart and runs the matching step; several workers (one per
//! service task) share the queue, so the fan-out runs in parallel. A message
//! is acked only once its step finished; a failure is redelivered after the
//! visibility timeout and dead-lettered if it keeps failing, without holding
//! up any other team or customer.

use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::domain::{
    drafting_job::DraftingJob,
    invoice_ports::{DraftingMessage, DraftingOperation, DraftingQueue, RawDraftingMessage},
};

#[cfg(test)]
mod test;

/// Wait after a failed receive; an idle queue is the long poll's business.
const RECEIVE_BACKOFF: Duration = Duration::from_secs(1);

/// Polls the drafting queue and runs what it finds.
pub struct DraftingWorker<J, Q> {
    job: J,
    queue: Q,
}

impl<J: DraftingJob, Q: DraftingQueue> DraftingWorker<J, Q> {
    /// A worker over the job and its queue.
    pub fn new(job: J, queue: Q) -> Self {
        Self { job, queue }
    }

    /// Poll until cancelled; a received batch is finished first.
    pub async fn run(&self, cancellation_token: CancellationToken) {
        loop {
            let received = tokio::select! {
                biased;
                () = cancellation_token.cancelled() => return,
                received = self.queue.receive() => received,
            };
            match received {
                Ok(messages) => {
                    for message in messages {
                        self.handle(message).await;
                    }
                }
                Err(error) => {
                    tracing::error!(
                        error_kind = error.kind(),
                        "failed to receive drafting messages"
                    );
                    tokio::select! {
                        biased;
                        () = cancellation_token.cancelled() => return,
                        () = tokio::time::sleep(RECEIVE_BACKOFF) => {}
                    }
                }
            }
        }
    }

    /// Run one message, and ack it when its step finished or it can never run.
    pub(crate) async fn handle(&self, message: RawDraftingMessage) {
        let operation = match serde_json::from_str::<DraftingMessage>(&message.body) {
            Ok(parsed) => parsed.operation,
            Err(_) => {
                // Not retryable; acking beats waiting for the dead letter.
                tracing::error!(
                    body_length = message.body.len(),
                    "discarding an unparseable drafting message"
                );
                self.ack(&message.receipt_handle).await;
                return;
            }
        };

        let outcome = match operation {
            DraftingOperation::Sweep => self.job.sweep().await.map(|_| ()),
            DraftingOperation::Team { team_id } => {
                self.job.ensure_drafts_for_team(team_id).await.map(|_| ())
            }
            DraftingOperation::Customer {
                team_id,
                customer_id,
            } => self
                .job
                .ensure_drafts_for_customer(team_id, customer_id)
                .await
                .map(|_| ()),
        };
        match outcome {
            Ok(()) => self.ack(&message.receipt_handle).await,
            // The step's span recorded the failure; the message comes back.
            Err(error) => {
                tracing::warn!(
                    error_kind = error.kind(),
                    "drafting step failed; leaving it for redelivery"
                );
            }
        }
    }

    async fn ack(&self, receipt_handle: &str) {
        if let Err(error) = self.queue.delete(receipt_handle).await {
            // It comes back after the visibility timeout; every step is safe
            // to repeat.
            tracing::error!(
                error_kind = error.kind(),
                "failed to delete a drafting message"
            );
        }
    }
}

//! The drafting queue on SQS. The wire format is pinned by the
//! `DraftingMessage` tests, and is what the daily schedule publishes.

use aws_sdk_sqs::{Client as SqsClient, types::SendMessageBatchRequestEntry};

use crate::domain::{
    invoice_ports::{DraftingMessage, DraftingPublisher, DraftingQueue, RawDraftingMessage},
    models::InvoicingError,
};

/// Most entries SQS accepts in one `SendMessageBatch`, and most messages
/// one receive returns.
const MAX_BATCH_SIZE: usize = 10;

/// Seconds a receive waits for work: long polling, since the queue is idle
/// for most of the day.
const WAIT_TIME_SECONDS: i32 = 20;

/// The drafting queue backed by SQS.
#[derive(Debug, Clone)]
pub struct SqsDraftingQueue {
    client: SqsClient,
    queue_url: String,
}

fn queue_error(error: impl std::error::Error + Send + Sync + 'static) -> InvoicingError {
    InvoicingError::internal(error)
}

impl SqsDraftingQueue {
    /// Point an adapter at a queue.
    pub fn new(client: SqsClient, queue_url: String) -> Self {
        Self { client, queue_url }
    }
}

impl DraftingQueue for SqsDraftingQueue {
    // No span: an idle poll exports nothing; each message gets its own.
    async fn receive(&self) -> Result<Vec<RawDraftingMessage>, InvoicingError> {
        let result = self
            .client
            .receive_message()
            .queue_url(&self.queue_url)
            .max_number_of_messages(i32::try_from(MAX_BATCH_SIZE).unwrap_or(1))
            .wait_time_seconds(WAIT_TIME_SECONDS)
            .send()
            .await
            .map_err(queue_error)?;
        Ok(result
            .messages
            .unwrap_or_default()
            .into_iter()
            .filter_map(|message| {
                // Without a body or handle it can be neither run nor acked;
                // the redrive policy clears it.
                let (Some(body), Some(receipt_handle)) = (message.body, message.receipt_handle)
                else {
                    tracing::error!("drafting message missing a body or receipt handle");
                    return None;
                };
                Some(RawDraftingMessage {
                    body,
                    receipt_handle,
                })
            })
            .collect())
    }

    #[tracing::instrument(name = "invoicing.drafting.delete", skip_all, err)]
    async fn delete(&self, receipt_handle: &str) -> Result<(), InvoicingError> {
        self.client
            .delete_message()
            .queue_url(&self.queue_url)
            .receipt_handle(receipt_handle)
            .send()
            .await
            .map_err(queue_error)?;
        Ok(())
    }
}

impl DraftingPublisher for SqsDraftingQueue {
    #[tracing::instrument(name = "invoicing.drafting.publish", skip_all, fields(messages = i64::try_from(messages.len()).unwrap_or(i64::MAX)), err)]
    async fn publish(&self, messages: &[DraftingMessage]) -> Result<(), InvoicingError> {
        for chunk in messages.chunks(MAX_BATCH_SIZE) {
            let entries = chunk
                .iter()
                .enumerate()
                .map(|(index, message)| {
                    let body = serde_json::to_string(message).map_err(queue_error)?;
                    SendMessageBatchRequestEntry::builder()
                        .id(index.to_string())
                        .message_body(body)
                        .build()
                        .map_err(queue_error)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let result = self
                .client
                .send_message_batch()
                .queue_url(&self.queue_url)
                .set_entries(Some(entries))
                .send()
                .await
                .map_err(queue_error)?;
            // All or nothing: a dropped entry would strand its team or
            // customer until the next day.
            if !result.failed().is_empty() {
                return Err(InvoicingError::Internal(
                    rootcause::report!(
                        "{} of {} drafting messages failed to send",
                        result.failed().len(),
                        chunk.len()
                    )
                    .into_dynamic(),
                ));
            }
        }
        Ok(())
    }
}

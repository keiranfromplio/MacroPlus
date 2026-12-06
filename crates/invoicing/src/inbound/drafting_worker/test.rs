use std::sync::Mutex;

use uuid::Uuid;

use super::*;
use crate::domain::{
    drafting_job::CustomerDrafting, invoice_ports::DraftingPublisher, invoices::SyncSummary,
    models::InvoicingError,
};

const TEAM: Uuid = Uuid::from_u128(0x10);
const CUSTOMER: Uuid = Uuid::from_u128(0x20);

/// Records which step ran; fails every step when `fail` is set.
#[derive(Default)]
struct FakeJob {
    calls: Mutex<Vec<DraftingOperation>>,
    fail: bool,
}

impl FakeJob {
    fn outcome<T>(&self, operation: DraftingOperation, value: T) -> Result<T, InvoicingError> {
        self.calls.lock().unwrap().push(operation);
        if self.fail {
            Err(InvoicingError::Conflict("busy".into()))
        } else {
            Ok(value)
        }
    }
}

impl DraftingJob for FakeJob {
    async fn sweep(&self) -> Result<usize, InvoicingError> {
        self.outcome(DraftingOperation::Sweep, 0)
    }

    async fn ensure_drafts_for_team(&self, team_id: Uuid) -> Result<usize, InvoicingError> {
        self.outcome(DraftingOperation::Team { team_id }, 0)
    }

    async fn ensure_drafts_for_customer(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
    ) -> Result<CustomerDrafting, InvoicingError> {
        self.outcome(
            DraftingOperation::Customer {
                team_id,
                customer_id,
            },
            CustomerDrafting::Synced(SyncSummary::default()),
        )
    }
}

#[derive(Default)]
struct FakeQueue {
    deleted: Mutex<Vec<String>>,
}

impl DraftingPublisher for FakeQueue {
    async fn publish(&self, _messages: &[DraftingMessage]) -> Result<(), InvoicingError> {
        Ok(())
    }
}

impl DraftingQueue for FakeQueue {
    async fn receive(&self) -> Result<Vec<RawDraftingMessage>, InvoicingError> {
        Ok(Vec::new())
    }

    async fn delete(&self, receipt_handle: &str) -> Result<(), InvoicingError> {
        self.deleted.lock().unwrap().push(receipt_handle.to_owned());
        Ok(())
    }
}

fn raw(body: &str) -> RawDraftingMessage {
    RawDraftingMessage {
        body: body.to_owned(),
        receipt_handle: "handle".to_owned(),
    }
}

#[test]
fn the_wire_format_is_pinned() {
    // The Pulumi schedule sends the sweep body literally.
    let sweep: DraftingMessage = serde_json::from_str(r#"{"operation":"sweep"}"#).unwrap();
    assert_eq!(sweep.operation, DraftingOperation::Sweep);
    let customer = DraftingMessage {
        operation: DraftingOperation::Customer {
            team_id: TEAM,
            customer_id: CUSTOMER,
        },
    };
    assert_eq!(
        serde_json::to_string(&customer).unwrap(),
        format!(
            r#"{{"operation":{{"customer":{{"teamId":"{TEAM}","customerId":"{CUSTOMER}"}}}}}}"#
        )
    );
    let team = DraftingMessage {
        operation: DraftingOperation::Team { team_id: TEAM },
    };
    assert_eq!(
        serde_json::to_string(&team).unwrap(),
        format!(r#"{{"operation":{{"team":{{"teamId":"{TEAM}"}}}}}}"#)
    );
}

#[tokio::test]
async fn each_message_runs_its_step_and_is_acked() {
    let worker = DraftingWorker::new(FakeJob::default(), FakeQueue::default());
    for operation in [
        DraftingOperation::Sweep,
        DraftingOperation::Team { team_id: TEAM },
        DraftingOperation::Customer {
            team_id: TEAM,
            customer_id: CUSTOMER,
        },
    ] {
        let body = serde_json::to_string(&DraftingMessage {
            operation: operation.clone(),
        })
        .unwrap();
        worker.handle(raw(&body)).await;
    }
    assert_eq!(worker.job.calls.lock().unwrap().len(), 3);
    assert_eq!(worker.queue.deleted.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn a_failed_step_is_left_for_redelivery() {
    let job = FakeJob {
        fail: true,
        ..FakeJob::default()
    };
    let worker = DraftingWorker::new(job, FakeQueue::default());
    worker.handle(raw(r#"{"operation":"sweep"}"#)).await;
    assert_eq!(worker.job.calls.lock().unwrap().len(), 1);
    assert!(worker.queue.deleted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_unparseable_message_is_acked_without_running() {
    let worker = DraftingWorker::new(FakeJob::default(), FakeQueue::default());
    worker.handle(raw("not json")).await;
    assert!(worker.job.calls.lock().unwrap().is_empty());
    assert_eq!(
        *worker.queue.deleted.lock().unwrap(),
        vec!["handle".to_owned()]
    );
}

#[tokio::test]
async fn a_cancelled_worker_stops() {
    let worker = DraftingWorker::new(FakeJob::default(), FakeQueue::default());
    let token = CancellationToken::new();
    token.cancel();
    worker.run(token).await;
}

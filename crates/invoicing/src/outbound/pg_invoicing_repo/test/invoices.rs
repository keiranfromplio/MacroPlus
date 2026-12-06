//! Recurring services, drafts and the drafting job against Postgres, through
//! the domain service so the transaction and the schema are both exercised.

use std::sync::{Arc, Mutex};

use chrono::{Datelike, NaiveDate};
use entity_access::domain::models::TeamRole;
use macro_user_id::user_id::MacroUserIdStr;

use super::*;
use crate::domain::{
    auth::InvoicingTeamReceipt,
    drafting_job::{CustomerDrafting, DraftingJob, DraftingJobService},
    invoice_ports::{DraftingMessage, DraftingOperation, DraftingPublisher, InvoiceRepository},
    invoices::{InvoiceService, NewOneOffInvoice},
    models::{
        Customer, InvoiceEventKind, InvoiceQuery, InvoiceStatus, LineKind, LinePatch,
        NewInvoiceLine, NewRecurringService, Product, Quantity, RecurringServicePatch,
        RecurringStatus,
    },
    ports::{CompanyNameSearch, InvoicingRollout, MemberAccessWriter},
    service::InvoicingServiceImpl,
};

struct Rollout;

#[async_trait::async_trait]
impl InvoicingRollout for Rollout {
    async fn enabled_for(&self, _user_id: &MacroUserIdStr<'_>) -> bool {
        true
    }
}

struct NoWriter;

#[async_trait::async_trait]
impl MemberAccessWriter for NoWriter {
    async fn set_invoicing_access(
        &self,
        _team_id: Uuid,
        _actor: &MacroUserIdStr<'_>,
        _member: &str,
        _enabled: bool,
    ) -> Result<(), InvoicingError> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl CompanyNameSearch for NoWriter {
    async fn companies_matching(
        &self,
        _team_id: Uuid,
        _user_id: &str,
        _term: &str,
        _among: &[Uuid],
    ) -> Result<Vec<Uuid>, InvoicingError> {
        Ok(Vec::new())
    }
}

#[derive(Default, Clone)]
struct Published(Arc<Mutex<Vec<DraftingMessage>>>);

impl DraftingPublisher for Published {
    async fn publish(&self, messages: &[DraftingMessage]) -> Result<(), InvoicingError> {
        self.0.lock().unwrap().extend_from_slice(messages);
        Ok(())
    }
}

struct World {
    pool: PgPool,
    repo: PgInvoicingRepository,
    service: InvoicingServiceImpl<PgInvoicingRepository>,
    team: Uuid,
    customer: Customer,
    product: Product,
}

impl World {
    async fn new(pool: PgPool) -> Self {
        let (repo, team, _) = setup(&pool).await;
        let rate = repo
            .insert_tax_rate(
                NewTaxRate {
                    name: "Standard".into(),
                    rate_basis_points: 2000,
                    xero_tax_type: None,
                }
                .into_tax_rate(team, Utc::now())
                .unwrap(),
            )
            .await
            .unwrap();
        repo.update_settings(team, |settings| {
            settings.apply(SettingsPatch {
                currency: Some(Some("GBP".into())),
                time_zone: Some(Some("Europe/London".into())),
                enabled: Some(true),
                default_tax_rate_id: Some(Some(rate.id)),
                ..SettingsPatch::default()
            })
        })
        .await
        .unwrap();
        let company = seed_company(&pool, team).await;
        let customer = repo
            .insert_customer(
                NewCustomer::default()
                    .into_customer(team, company, Utc::now())
                    .unwrap(),
            )
            .await
            .unwrap();
        let product = repo
            .insert_product(
                product("Support plan", None)
                    .into_product(team, Utc::now())
                    .unwrap(),
            )
            .await
            .unwrap();
        let service = InvoicingServiceImpl::new(
            repo.clone(),
            Arc::new(Rollout),
            Arc::new(NoWriter),
            Arc::new(NoWriter),
        );
        Self {
            pool,
            repo,
            service,
            team,
            customer,
            product,
        }
    }

    fn admin(&self) -> InvoicingTeamReceipt {
        InvoicingTeamReceipt::dangerously_for(self.team, ADMIN, TeamRole::Admin)
    }

    fn new_service(&self) -> NewRecurringService {
        NewRecurringService {
            customer_id: self.customer.id,
            site_id: None,
            product_id: self.product.id,
            description: None,
            quantity: Quantity::ONE,
            price_override_minor: None,
            interval_months: Some(1),
            bill_in_advance: Some(true),
            start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            end_date: None,
        }
    }

    fn job(&self, published: Published) -> DraftingJobService<PgInvoicingRepository, Published> {
        DraftingJobService::new(self.repo.clone(), published)
    }
}

fn text_line(description: &str) -> NewInvoiceLine {
    NewInvoiceLine {
        kind: LineKind::Text,
        product_id: None,
        description: Some(description.into()),
        quantity: None,
        unit_price_minor: None,
        tax_rate_id: None,
        site_id: None,
        index: None,
    }
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn a_recurring_service_lands_on_the_open_draft_and_follows_changes(pool: PgPool) {
    let world = World::new(pool).await;
    let admin = world.admin();
    let created = world
        .service
        .create_recurring_service(&admin, world.new_service())
        .await
        .unwrap();
    assert_eq!(created.status, RecurringStatus::Active);

    let draft = world
        .service
        .open_draft(&admin, world.customer.id, None)
        .await
        .unwrap()
        .expect("the service change made the draft");
    assert_eq!(draft.status, InvoiceStatus::Draft);
    assert_eq!(draft.issue_date.day(), 1);
    assert_eq!(draft.due_date.day(), 20);
    assert_eq!(draft.totals.subtotal_minor, 1000);
    assert_eq!(draft.totals.tax_minor, 200);

    // Ensuring again is a no-op.
    let ensured = world
        .service
        .ensure_open_draft(&admin, world.customer.id, None)
        .await
        .unwrap();
    assert_eq!(ensured.invoice, draft);
    assert_eq!(ensured.lines.len(), 1);
    assert_eq!(ensured.lines[0].recurring_service_id, Some(created.id));

    // The draft follows the service in the same transaction.
    world
        .service
        .update_recurring_service(
            &admin,
            created.id,
            RecurringServicePatch {
                quantity: Some(Quantity::parse("2.5").unwrap()),
                price_override_minor: Some(Some(400)),
                ..RecurringServicePatch::default()
            },
        )
        .await
        .unwrap();
    let after = world.service.invoice(&admin, draft.id).await.unwrap();
    assert_eq!(after.row_version, draft.row_version + 1);
    assert_eq!(after.totals.subtotal_minor, 1000);

    world
        .service
        .update_recurring_service(
            &admin,
            created.id,
            RecurringServicePatch {
                status: Some(RecurringStatus::Paused),
                ..RecurringServicePatch::default()
            },
        )
        .await
        .unwrap();
    let lines = world.service.invoice_lines(&admin, draft.id).await.unwrap();
    assert!(lines.is_empty());

    let events = world
        .service
        .invoice_events(&admin, draft.id)
        .await
        .unwrap();
    let kinds: Vec<InvoiceEventKind> = events.iter().map(|event| event.kind).collect();
    assert_eq!(
        kinds,
        [
            InvoiceEventKind::RecurringSynced,
            InvoiceEventKind::RecurringSynced,
            InvoiceEventKind::Drafted
        ]
    );
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn lines_are_edited_against_the_row_version(pool: PgPool) {
    let world = World::new(pool).await;
    let admin = world.admin();
    world
        .service
        .create_recurring_service(&admin, world.new_service())
        .await
        .unwrap();
    let draft = world
        .service
        .ensure_open_draft(&admin, world.customer.id, None)
        .await
        .unwrap();
    let version = draft.invoice.row_version;
    let recurring = draft.lines[0].clone();

    let added = world
        .service
        .add_line(
            &admin,
            draft.invoice.id,
            version,
            NewInvoiceLine {
                kind: LineKind::Product,
                product_id: Some(world.product.id),
                description: None,
                quantity: Some(Quantity::parse("3").unwrap()),
                unit_price_minor: None,
                tax_rate_id: None,
                site_id: None,
                index: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(added.lines.len(), 2);
    assert_eq!(added.invoice.row_version, version + 1);
    assert_eq!(added.invoice.totals.subtotal_minor, 4000);

    let stale = world
        .service
        .add_line(&admin, draft.invoice.id, version, text_line("Late"))
        .await;
    assert!(matches!(stale, Err(InvoicingError::Conflict(_))));

    let with_text = world
        .service
        .add_line(
            &admin,
            draft.invoice.id,
            added.invoice.row_version,
            text_line("Thank you"),
        )
        .await
        .unwrap();
    let ids: Vec<Uuid> = with_text.lines.iter().rev().map(|line| line.id).collect();
    let reordered = world
        .service
        .reorder_lines(
            &admin,
            draft.invoice.id,
            with_text.invoice.row_version,
            ids.clone(),
        )
        .await
        .unwrap();
    let order: Vec<Uuid> = reordered.lines.iter().map(|line| line.id).collect();
    assert_eq!(order, ids);

    let refused = world
        .service
        .remove_line(
            &admin,
            draft.invoice.id,
            recurring.id,
            reordered.invoice.row_version,
        )
        .await;
    assert!(matches!(refused, Err(InvoicingError::Conflict(_))));

    let edited = world
        .service
        .update_line(
            &admin,
            draft.invoice.id,
            recurring.id,
            reordered.invoice.row_version,
            LinePatch {
                unit_price_minor: Some(Some(1)),
                ..LinePatch::default()
            },
        )
        .await
        .unwrap();
    let line = edited
        .lines
        .iter()
        .find(|line| line.id == recurring.id)
        .unwrap();
    assert!(line.hand_edited);
    assert_eq!(line.charge.unwrap().unit_price_minor, 1);

    let reset = world
        .service
        .reset_line(
            &admin,
            draft.invoice.id,
            recurring.id,
            edited.invoice.row_version,
        )
        .await
        .unwrap();
    let line = reset
        .lines
        .iter()
        .find(|line| line.id == recurring.id)
        .unwrap();
    assert!(!line.hand_edited);
    assert_eq!(line.charge.unwrap().unit_price_minor, 1000);

    let text = reset
        .lines
        .iter()
        .find(|line| line.kind == LineKind::Text)
        .unwrap();
    let removed = world
        .service
        .remove_line(&admin, draft.invoice.id, text.id, reset.invoice.row_version)
        .await
        .unwrap();
    assert_eq!(removed.lines.len(), 2);
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn invoices_block_hard_deletes_and_one_offs_sit_beside_the_draft(pool: PgPool) {
    let world = World::new(pool).await;
    let admin = world.admin();
    let draft = world
        .service
        .ensure_open_draft(&admin, world.customer.id, None)
        .await
        .unwrap();
    world
        .service
        .add_line(
            &admin,
            draft.invoice.id,
            draft.invoice.row_version,
            NewInvoiceLine {
                kind: LineKind::Labour,
                product_id: Some(world.product.id),
                description: Some("Call-out".into()),
                quantity: Some(Quantity::parse("1.5").unwrap()),
                unit_price_minor: Some(6000),
                tax_rate_id: None,
                site_id: None,
                index: None,
            },
        )
        .await
        .unwrap();

    assert!(matches!(
        world
            .repo
            .delete_product(world.team, world.product.id)
            .await,
        Err(InvoicingError::Conflict(_))
    ));
    assert!(matches!(
        world
            .repo
            .delete_customer(world.team, world.customer.id)
            .await,
        Err(InvoicingError::Conflict(_))
    ));

    // The open-draft key is the database's too.
    let twin = sqlx::query!(
        "INSERT INTO invoicing_invoices (id, team_id, customer_id, status, one_off, issue_date, due_date, currency)
         VALUES ($1, $2, $3, 'draft', false, $4, $4, 'GBP')",
        Uuid::now_v7(),
        world.team,
        world.customer.id,
        draft.invoice.issue_date
    )
    .execute(&world.pool)
    .await;
    assert!(twin.is_err());

    let one_off = world
        .service
        .create_one_off_invoice(
            &admin,
            NewOneOffInvoice {
                customer_id: world.customer.id,
                site_id: None,
                issue_date: draft.invoice.issue_date,
                due_date: None,
            },
        )
        .await
        .unwrap();
    assert!(one_off.invoice.one_off);
    assert_eq!(one_off.invoice.due_date, draft.invoice.due_date);

    let page = world
        .service
        .invoices(
            &admin,
            InvoiceQuery {
                customer_id: Some(world.customer.id),
                status: Some(InvoiceStatus::Draft),
                issued_from: None,
                issued_to: None,
                after: None,
                limit: 1,
            },
        )
        .await
        .unwrap();
    assert_eq!(page.invoices.len(), 1);
    let next = world
        .service
        .invoices(
            &admin,
            InvoiceQuery {
                customer_id: None,
                status: None,
                issued_from: Some(draft.invoice.issue_date),
                issued_to: Some(draft.invoice.issue_date),
                after: page.next,
                limit: 1,
            },
        )
        .await
        .unwrap();
    assert_eq!(next.invoices.len(), 1);
    assert_ne!(next.invoices[0].id, page.invoices[0].id);

    let stale = world
        .service
        .delete_draft(&admin, one_off.invoice.id, 0)
        .await;
    assert!(matches!(stale, Err(InvoicingError::Conflict(_))));
    world
        .service
        .delete_draft(&admin, one_off.invoice.id, one_off.invoice.row_version)
        .await
        .unwrap();
    let events = world
        .service
        .invoice_events(&admin, one_off.invoice.id)
        .await
        .unwrap();
    assert_eq!(events[0].kind, InvoiceEventKind::Deleted);
    assert!(matches!(
        world.service.invoice(&admin, one_off.invoice.id).await,
        Err(InvoicingError::NotFound(_))
    ));
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn deleting_a_service_takes_its_draft_line(pool: PgPool) {
    let world = World::new(pool).await;
    let admin = world.admin();
    let created = world
        .service
        .create_recurring_service(&admin, world.new_service())
        .await
        .unwrap();
    world
        .service
        .delete_recurring_service(&admin, created.id)
        .await
        .unwrap();
    let draft = world
        .service
        .open_draft(&admin, world.customer.id, None)
        .await
        .unwrap()
        .unwrap();
    assert!(
        world
            .service
            .invoice_lines(&admin, draft.id)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        world
            .service
            .recurring_services(&admin, world.customer.id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn the_job_fans_out_and_drafts_each_customer_once(pool: PgPool) {
    let world = World::new(pool).await;
    let admin = world.admin();
    // Straight into storage, so no draft exists yet.
    let service = world
        .new_service()
        .into_service(&world.product, Utc::now())
        .unwrap();
    let mut store = world.repo.begin().await.unwrap();
    crate::domain::invoice_ports::InvoiceStore::insert_service(&mut store, &service)
        .await
        .unwrap();
    crate::domain::invoice_ports::InvoiceStore::commit(store)
        .await
        .unwrap();

    let published = Published::default();
    let job = world.job(published.clone());
    assert_eq!(job.sweep().await.unwrap(), 1);
    assert_eq!(
        published.0.lock().unwrap().last().unwrap().operation,
        DraftingOperation::Team {
            team_id: world.team
        }
    );
    assert_eq!(job.ensure_drafts_for_team(world.team).await.unwrap(), 1);
    assert_eq!(
        published.0.lock().unwrap().last().unwrap().operation,
        DraftingOperation::Customer {
            team_id: world.team,
            customer_id: world.customer.id
        }
    );

    let first = job
        .ensure_drafts_for_customer(world.team, world.customer.id)
        .await
        .unwrap();
    let CustomerDrafting::Synced(summary) = first else {
        panic!("the customer is drafted");
    };
    assert_eq!((summary.drafts_created, summary.lines_changed), (1, 1));
    let again = job
        .ensure_drafts_for_customer(world.team, world.customer.id)
        .await
        .unwrap();
    assert_eq!(
        again,
        CustomerDrafting::Synced(Default::default()),
        "a second run changes nothing"
    );

    let draft = world
        .service
        .open_draft(&admin, world.customer.id, None)
        .await
        .unwrap()
        .unwrap();
    let events = world
        .service
        .invoice_events(&admin, draft.id)
        .await
        .unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].actor_user_id, None);

    // A team that switches invoicing off is skipped.
    world
        .repo
        .update_settings(world.team, |settings| {
            settings.apply(SettingsPatch {
                enabled: Some(false),
                ..SettingsPatch::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(job.sweep().await.unwrap(), 0);
    assert_eq!(
        job.ensure_drafts_for_customer(world.team, world.customer.id)
            .await
            .unwrap(),
        CustomerDrafting::Skipped
    );
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn a_one_off_header_moves_and_lines_insert_where_asked(pool: PgPool) {
    let world = World::new(pool).await;
    let admin = world.admin();
    let issue = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
    let one_off = world
        .service
        .create_one_off_invoice(
            &admin,
            NewOneOffInvoice {
                customer_id: world.customer.id,
                site_id: None,
                issue_date: issue,
                due_date: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        one_off.invoice.due_date,
        NaiveDate::from_ymd_opt(2026, 3, 20).unwrap()
    );
    let first = world
        .service
        .add_line(&admin, one_off.invoice.id, 1, text_line("Second"))
        .await
        .unwrap();
    let both = world
        .service
        .add_line(
            &admin,
            one_off.invoice.id,
            first.invoice.row_version,
            NewInvoiceLine {
                index: Some(0),
                ..text_line("First")
            },
        )
        .await
        .unwrap();
    let texts: Vec<(&str, i32)> = both
        .lines
        .iter()
        .map(|line| (line.description.as_str(), line.position))
        .collect();
    assert_eq!(texts, [("First", 0), ("Second", 1)]);

    let moved = world
        .service
        .update_header(
            &admin,
            one_off.invoice.id,
            both.invoice.row_version,
            crate::domain::models::InvoiceHeaderPatch {
                issue_date: Some(NaiveDate::from_ymd_opt(2026, 4, 2).unwrap()),
                due_date: Some(NaiveDate::from_ymd_opt(2026, 4, 30).unwrap()),
                site_id: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(moved.invoice.issue_date.day(), 2);
    let stored = world
        .service
        .invoice(&admin, one_off.invoice.id)
        .await
        .unwrap();
    assert_eq!(
        (stored.issue_date, stored.due_date, stored.row_version),
        (
            moved.invoice.issue_date,
            moved.invoice.due_date,
            moved.invoice.row_version
        )
    );

    let backwards = world
        .service
        .update_header(
            &admin,
            one_off.invoice.id,
            moved.invoice.row_version,
            crate::domain::models::InvoiceHeaderPatch {
                due_date: Some(NaiveDate::from_ymd_opt(2026, 4, 1).unwrap()),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(backwards, Err(InvoicingError::Invalid(_))));

    // A monthly draft keeps its date.
    let draft = world
        .service
        .ensure_open_draft(&admin, world.customer.id, None)
        .await
        .unwrap();
    let refused = world
        .service
        .update_header(
            &admin,
            draft.invoice.id,
            draft.invoice.row_version,
            crate::domain::models::InvoiceHeaderPatch {
                issue_date: Some(issue),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(refused, Err(InvoicingError::Invalid(_))));
}

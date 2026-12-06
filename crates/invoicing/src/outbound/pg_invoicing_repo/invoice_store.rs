//! [`InvoiceStore`] over one Postgres transaction.

use chrono::NaiveDate;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::{
    Violation, catalogue, customers,
    invoices::{self, InvoiceRow},
    storage, violation,
};
use crate::domain::{
    invoice_ports::{BilledPeriod, InvoiceStore},
    models::{
        Customer, CustomerPrice, CustomerSite, Invoice, InvoiceEvent, InvoiceLine, InvoicingError,
        Product, RecurringService,
    },
};

/// One invoicing transaction; dropped without commit, it rolls back.
pub struct PgInvoiceStore {
    tx: Transaction<'static, Postgres>,
}

impl PgInvoiceStore {
    pub(super) async fn begin(pool: &sqlx::PgPool) -> Result<Self, InvoicingError> {
        let mut tx = pool.begin().await.map_err(storage)?;
        // The pool sets no timeout, and these transactions hold row locks.
        sqlx::query!("SET LOCAL statement_timeout = '10s'")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        Ok(Self { tx })
    }

    fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }
}

fn service_write(error: sqlx::Error) -> InvoicingError {
    match violation(&error) {
        Some(Violation::ForeignKey) => InvoicingError::NotFound("customer, site or product"),
        _ => storage(error),
    }
}

fn header_write(error: sqlx::Error) -> InvoicingError {
    match violation(&error) {
        Some(Violation::ForeignKey) => InvoicingError::NotFound("site"),
        Some(Violation::Unique) => {
            InvoicingError::Conflict("the customer already has an open draft for that date".into())
        }
        None => storage(error),
    }
}

fn line_write(error: sqlx::Error) -> InvoicingError {
    match violation(&error) {
        Some(Violation::Unique) => InvoicingError::Conflict(
            "this recurring service's period is already on an invoice".into(),
        ),
        Some(Violation::ForeignKey) => InvoicingError::NotFound("product, site or tax rate"),
        _ => storage(error),
    }
}

/// Insert or replace `lines` of `invoice_id` in one statement. A line that
/// moved from another draft of the same team takes its new invoice.
async fn upsert_lines(
    conn: &mut PgConnection,
    team_id: Uuid,
    invoice_id: Uuid,
    lines: &[&InvoiceLine],
) -> Result<(), InvoicingError> {
    if lines.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = lines.iter().map(|line| line.id).collect();
    let positions: Vec<i32> = lines.iter().map(|line| line.position).collect();
    let kinds: Vec<&'static str> = lines.iter().map(|line| line.kind.into()).collect();
    let sites: Vec<Option<Uuid>> = lines.iter().map(|line| line.site_id).collect();
    let services: Vec<Option<Uuid>> = lines.iter().map(|line| line.recurring_service_id).collect();
    let period_starts: Vec<Option<NaiveDate>> = lines
        .iter()
        .map(|line| line.period.map(|period| period.start))
        .collect();
    let period_ends: Vec<Option<NaiveDate>> = lines
        .iter()
        .map(|line| line.period.map(|period| period.end))
        .collect();
    let products: Vec<Option<Uuid>> = lines.iter().map(|line| line.product_id).collect();
    let descriptions: Vec<&str> = lines.iter().map(|line| line.description.as_str()).collect();
    let quantities: Vec<Option<i64>> = lines
        .iter()
        .map(|line| line.charge.map(|charge| charge.quantity.thousandths()))
        .collect();
    let prices: Vec<Option<i64>> = lines
        .iter()
        .map(|line| line.charge.map(|charge| charge.unit_price_minor))
        .collect();
    let tax_rates: Vec<Option<Uuid>> = lines
        .iter()
        .map(|line| line.charge.and_then(|charge| charge.tax_rate_id))
        .collect();
    let tax_basis_points: Vec<Option<i32>> = lines
        .iter()
        .map(|line| {
            line.charge
                .and_then(|charge| charge.tax_basis_points)
                .map(i32::from)
        })
        .collect();
    let hand_edited: Vec<bool> = lines.iter().map(|line| line.hand_edited).collect();
    let tasks: Vec<Option<Uuid>> = lines.iter().map(|line| line.task_id).collect();

    sqlx::query!(
        r#"INSERT INTO invoicing_invoice_lines (
               id, team_id, invoice_id, position, kind, site_id, recurring_service_id,
               period_start, period_end, product_id, description, quantity, unit_price_minor,
               tax_rate_id, tax_basis_points, hand_edited, task_id
           )
           SELECT l.id, $1, $2, l.position, l.kind, l.site_id, l.recurring_service_id,
                  l.period_start, l.period_end, l.product_id, l.description,
                  l.quantity_thousandths::numeric / 1000, l.unit_price_minor, l.tax_rate_id,
                  l.tax_basis_points, l.hand_edited, l.task_id
           FROM unnest(
               $3::uuid[], $4::int4[], $5::text[], $6::uuid[], $7::uuid[], $8::date[],
               $9::date[], $10::uuid[], $11::text[], $12::int8[], $13::int8[], $14::uuid[],
               $15::int4[], $16::bool[], $17::uuid[]
           ) AS l(id, position, kind, site_id, recurring_service_id, period_start, period_end,
                  product_id, description, quantity_thousandths, unit_price_minor,
                  tax_rate_id, tax_basis_points, hand_edited, task_id)
           ON CONFLICT (id) DO UPDATE SET
               invoice_id = EXCLUDED.invoice_id,
               position = EXCLUDED.position,
               kind = EXCLUDED.kind,
               site_id = EXCLUDED.site_id,
               recurring_service_id = EXCLUDED.recurring_service_id,
               period_start = EXCLUDED.period_start,
               period_end = EXCLUDED.period_end,
               product_id = EXCLUDED.product_id,
               description = EXCLUDED.description,
               quantity = EXCLUDED.quantity,
               unit_price_minor = EXCLUDED.unit_price_minor,
               tax_rate_id = EXCLUDED.tax_rate_id,
               tax_basis_points = EXCLUDED.tax_basis_points,
               hand_edited = EXCLUDED.hand_edited,
               task_id = EXCLUDED.task_id,
               updated_at = now()
           WHERE invoicing_invoice_lines.team_id = EXCLUDED.team_id"#,
        team_id,
        invoice_id,
        &ids,
        &positions,
        &kinds as &[&str],
        &sites as &[Option<Uuid>],
        &services as &[Option<Uuid>],
        &period_starts as &[Option<NaiveDate>],
        &period_ends as &[Option<NaiveDate>],
        &products as &[Option<Uuid>],
        &descriptions as &[&str],
        &quantities as &[Option<i64>],
        &prices as &[Option<i64>],
        &tax_rates as &[Option<Uuid>],
        &tax_basis_points as &[Option<i32>],
        &hand_edited,
        &tasks as &[Option<Uuid>],
    )
    .execute(conn)
    .await
    .map_err(line_write)?;
    Ok(())
}

impl InvoiceStore for PgInvoiceStore {
    async fn lock_customer(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
    ) -> Result<Option<Customer>, InvoicingError> {
        customers::lock_customer(self.conn(), team_id, customer_id).await
    }

    async fn customer_services(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> Result<Vec<RecurringService>, InvoicingError> {
        invoices::recurring_services(self.conn(), team_id, customer_id, limit).await
    }

    #[tracing::instrument(name = "invoicing.db.insert_service", skip_all, fields(team_id = %service.team_id, recurring_service_id = %service.id), err)]
    async fn insert_service(&mut self, service: &RecurringService) -> Result<(), InvoicingError> {
        let status: &'static str = service.status.into();
        sqlx::query!(
            r#"INSERT INTO invoicing_recurring_services (
                   id, team_id, customer_id, site_id, product_id, description, quantity,
                   price_override_minor, interval_months, bill_in_advance, start_date, end_date,
                   status, created_at, updated_at
               )
               VALUES ($1, $2, $3, $4, $5, $6, $7::int8::numeric / 1000, $8, $9, $10, $11, $12,
                       $13, $14, $15)"#,
            service.id,
            service.team_id,
            service.customer_id,
            service.site_id,
            service.product_id,
            service.description,
            service.quantity.thousandths(),
            service.price_override_minor,
            i16::from(service.interval.months()),
            service.bill_in_advance,
            service.start_date,
            service.end_date,
            status,
            service.created_at,
            service.updated_at,
        )
        .execute(self.conn())
        .await
        .map_err(service_write)?;
        Ok(())
    }

    #[tracing::instrument(name = "invoicing.db.update_service", skip_all, fields(team_id = %service.team_id, recurring_service_id = %service.id), err)]
    async fn update_service(&mut self, service: &RecurringService) -> Result<(), InvoicingError> {
        let status: &'static str = service.status.into();
        let updated = sqlx::query!(
            r#"UPDATE invoicing_recurring_services SET
                   site_id = $3, description = $4, quantity = $5::int8::numeric / 1000,
                   price_override_minor = $6, interval_months = $7, bill_in_advance = $8,
                   start_date = $9, end_date = $10, status = $11, updated_at = $12
               WHERE id = $1 AND team_id = $2"#,
            service.id,
            service.team_id,
            service.site_id,
            service.description,
            service.quantity.thousandths(),
            service.price_override_minor,
            i16::from(service.interval.months()),
            service.bill_in_advance,
            service.start_date,
            service.end_date,
            status,
            service.updated_at,
        )
        .execute(self.conn())
        .await
        .map_err(service_write)?;
        if updated.rows_affected() == 0 {
            return Err(InvoicingError::NotFound("recurring service"));
        }
        Ok(())
    }

    #[tracing::instrument(name = "invoicing.db.delete_service", skip_all, fields(team_id = %team_id, recurring_service_id = %id), err)]
    async fn delete_service(&mut self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        let deleted = sqlx::query!(
            "DELETE FROM invoicing_recurring_services WHERE id = $1 AND team_id = $2",
            id,
            team_id,
        )
        .execute(self.conn())
        .await
        .map_err(|error| match violation(&error) {
            Some(Violation::ForeignKey) => InvoicingError::Conflict(
                "this service is billed on an invoice; end it instead".into(),
            ),
            _ => storage(error),
        })?;
        if deleted.rows_affected() == 0 {
            return Err(InvoicingError::NotFound("recurring service"));
        }
        Ok(())
    }

    async fn products(
        &mut self,
        team_id: Uuid,
        ids: &[Uuid],
    ) -> Result<Vec<Product>, InvoicingError> {
        catalogue::products_by_ids(self.conn(), team_id, ids).await
    }

    async fn customer_prices(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
        product_ids: &[Uuid],
    ) -> Result<Vec<CustomerPrice>, InvoicingError> {
        customers::customer_prices_for(self.conn(), team_id, customer_id, product_ids).await
    }

    async fn site(
        &mut self,
        team_id: Uuid,
        id: Uuid,
    ) -> Result<Option<CustomerSite>, InvoicingError> {
        customers::site(self.conn(), team_id, id).await
    }

    #[tracing::instrument(name = "invoicing.db.lock_invoice", skip_all, fields(team_id = %team_id, invoice_id = %id), err)]
    async fn lock_invoice(
        &mut self,
        team_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Invoice>, InvoicingError> {
        sqlx::query_as!(
            InvoiceRow,
            r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date, due_date,
                      currency, subtotal_minor, tax_minor, total_minor, row_version, created_at,
                      updated_at
               FROM invoicing_invoices
               WHERE id = $1 AND team_id = $2
               FOR UPDATE"#,
            id,
            team_id,
        )
        .fetch_optional(self.conn())
        .await
        .map_err(storage)?
        .map(Invoice::try_from)
        .transpose()
    }

    #[tracing::instrument(name = "invoicing.db.lock_open_drafts", skip_all, fields(team_id = %team_id, customer_id = %customer_id), err)]
    async fn lock_open_drafts(
        &mut self,
        team_id: Uuid,
        customer_id: Uuid,
        issue_date: NaiveDate,
    ) -> Result<Vec<Invoice>, InvoicingError> {
        sqlx::query_as!(
            InvoiceRow,
            r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date, due_date,
                      currency, subtotal_minor, tax_minor, total_minor, row_version, created_at,
                      updated_at
               FROM invoicing_invoices
               WHERE customer_id = $1 AND issue_date = $2 AND team_id = $3
                 AND status = 'draft' AND NOT one_off
               ORDER BY id
               FOR UPDATE"#,
            customer_id,
            issue_date,
            team_id,
        )
        .fetch_all(self.conn())
        .await
        .map_err(storage)?
        .into_iter()
        .map(Invoice::try_from)
        .collect()
    }

    async fn lines(
        &mut self,
        team_id: Uuid,
        invoice_id: Uuid,
        limit: i64,
    ) -> Result<Vec<InvoiceLine>, InvoicingError> {
        invoices::invoice_lines(self.conn(), team_id, invoice_id, limit).await
    }

    /// Through the `(recurring_service_id, period_start)` unique index.
    #[tracing::instrument(name = "invoicing.db.billed_periods", skip_all, fields(team_id = %team_id, services = service_ids.len()), err)]
    async fn billed_periods(
        &mut self,
        team_id: Uuid,
        service_ids: &[Uuid],
        period_starts: &[NaiveDate],
    ) -> Result<Vec<BilledPeriod>, InvoicingError> {
        if service_ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query!(
            r#"SELECT recurring_service_id AS "recurring_service_id!", period_start AS "period_start!",
                      invoice_id
               FROM invoicing_invoice_lines
               WHERE recurring_service_id = ANY($1) AND period_start = ANY($2)
                 AND team_id = $3"#,
            service_ids,
            period_starts,
            team_id,
        )
        .fetch_all(self.conn())
        .await
        .map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|row| BilledPeriod {
                recurring_service_id: row.recurring_service_id,
                period_start: row.period_start,
                invoice_id: row.invoice_id,
            })
            .collect())
    }

    #[tracing::instrument(name = "invoicing.db.insert_invoice", skip_all, fields(team_id = %invoice.team_id, invoice_id = %invoice.id, lines = lines.len()), err)]
    async fn insert_invoice(
        &mut self,
        invoice: &Invoice,
        lines: &[InvoiceLine],
    ) -> Result<(), InvoicingError> {
        let status: &'static str = invoice.status.into();
        sqlx::query!(
            r#"INSERT INTO invoicing_invoices (
                   id, team_id, customer_id, site_id, status, one_off, issue_date, due_date,
                   currency, subtotal_minor, tax_minor, total_minor, row_version, created_at,
                   updated_at
               )
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)"#,
            invoice.id,
            invoice.team_id,
            invoice.customer_id,
            invoice.site_id,
            status,
            invoice.one_off,
            invoice.issue_date,
            invoice.due_date,
            invoice.currency.as_str(),
            invoice.totals.subtotal_minor,
            invoice.totals.tax_minor,
            invoice.totals.total_minor,
            invoice.row_version,
            invoice.created_at,
            invoice.updated_at,
        )
        .execute(self.conn())
        .await
        .map_err(|error| match violation(&error) {
            Some(Violation::Unique) => InvoicingError::Conflict(
                "an open draft for this customer and date already exists".into(),
            ),
            Some(Violation::ForeignKey) => InvoicingError::NotFound("customer or site"),
            _ => storage(error),
        })?;
        let lines: Vec<&InvoiceLine> = lines.iter().collect();
        upsert_lines(self.conn(), invoice.team_id, invoice.id, &lines).await
    }

    #[tracing::instrument(name = "invoicing.db.save_invoice", skip_all, fields(team_id = %invoice.team_id, invoice_id = %invoice.id, changed = tracing::field::Empty, removed = tracing::field::Empty), err)]
    async fn save_invoice(
        &mut self,
        previous_version: i64,
        invoice: &Invoice,
        before: &[InvoiceLine],
        after: &[InvoiceLine],
    ) -> Result<(), InvoicingError> {
        let updated = sqlx::query!(
            r#"UPDATE invoicing_invoices SET
                   subtotal_minor = $4, tax_minor = $5, total_minor = $6, row_version = $7,
                   updated_at = $8, site_id = $9, issue_date = $10, due_date = $11
               WHERE id = $1 AND team_id = $2 AND row_version = $3"#,
            invoice.id,
            invoice.team_id,
            previous_version,
            invoice.totals.subtotal_minor,
            invoice.totals.tax_minor,
            invoice.totals.total_minor,
            invoice.row_version,
            invoice.updated_at,
            invoice.site_id,
            invoice.issue_date,
            invoice.due_date,
        )
        .execute(self.conn())
        .await
        .map_err(header_write)?;
        if updated.rows_affected() == 0 {
            return Err(InvoicingError::Conflict(
                "the invoice changed since you loaded it; reload and try again".into(),
            ));
        }

        let removed: Vec<Uuid> = before
            .iter()
            .filter(|line| !after.iter().any(|kept| kept.id == line.id))
            .map(|line| line.id)
            .collect();
        let changed: Vec<&InvoiceLine> =
            after.iter().filter(|line| !before.contains(line)).collect();
        let span = tracing::Span::current();
        span.record("changed", i64::try_from(changed.len()).unwrap_or(i64::MAX));
        span.record("removed", i64::try_from(removed.len()).unwrap_or(i64::MAX));

        if !removed.is_empty() {
            // Scoped to this invoice: a line that moved to another draft in
            // this transaction is no longer this invoice's.
            sqlx::query!(
                r#"DELETE FROM invoicing_invoice_lines
                   WHERE invoice_id = $1 AND team_id = $2 AND id = ANY($3)"#,
                invoice.id,
                invoice.team_id,
                &removed,
            )
            .execute(self.conn())
            .await
            .map_err(storage)?;
        }
        upsert_lines(self.conn(), invoice.team_id, invoice.id, &changed).await
    }

    #[tracing::instrument(name = "invoicing.db.delete_invoice", skip_all, fields(team_id = %team_id, invoice_id = %id), err)]
    async fn delete_invoice(&mut self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        let deleted = sqlx::query!(
            "DELETE FROM invoicing_invoices WHERE id = $1 AND team_id = $2 AND status = 'draft'",
            id,
            team_id,
        )
        .execute(self.conn())
        .await
        .map_err(storage)?;
        if deleted.rows_affected() == 0 {
            return Err(InvoicingError::NotFound("invoice"));
        }
        Ok(())
    }

    async fn insert_event(&mut self, event: &InvoiceEvent) -> Result<(), InvoicingError> {
        invoices::insert_event(self.conn(), event).await
    }

    async fn commit(self) -> Result<(), InvoicingError> {
        self.tx.commit().await.map_err(storage)
    }
}

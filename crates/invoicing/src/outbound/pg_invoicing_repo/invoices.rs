//! `invoicing_recurring_services`, `invoicing_invoices`,
//! `invoicing_invoice_lines` and `invoicing_events`: rows and reads.
//! Quantities are `NUMERIC(12,3)` in the table and thousandths in Rust; the
//! queries convert with `* 1000` and `/ 1000`, which is exact.

use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{corrupt, storage};
use crate::domain::models::{
    CurrencyCode, Invoice, InvoiceCursor, InvoiceEvent, InvoiceEventKind, InvoiceLine, InvoicePage,
    InvoiceQuery, InvoiceStatus, InvoiceTotals, InvoicingError, LineCharge, LineKind, LinePeriod,
    Quantity, RecurringService, RecurringStatus, ServiceInterval,
};

pub(super) struct ServiceRow {
    pub(super) id: Uuid,
    pub(super) team_id: Uuid,
    pub(super) customer_id: Uuid,
    pub(super) site_id: Option<Uuid>,
    pub(super) product_id: Uuid,
    pub(super) description: Option<String>,
    pub(super) quantity_thousandths: Option<i64>,
    pub(super) price_override_minor: Option<i64>,
    pub(super) interval_months: i16,
    pub(super) bill_in_advance: bool,
    pub(super) start_date: NaiveDate,
    pub(super) end_date: Option<NaiveDate>,
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
}

impl TryFrom<ServiceRow> for RecurringService {
    type Error = InvoicingError;

    fn try_from(row: ServiceRow) -> Result<Self, Self::Error> {
        let quantity = row
            .quantity_thousandths
            .ok_or_else(|| corrupt("quantity"))
            .and_then(|thousandths| {
                Quantity::from_thousandths(thousandths).map_err(|_| corrupt("quantity"))
            })?;
        let interval = u8::try_from(row.interval_months)
            .ok()
            .and_then(|months| ServiceInterval::from_months(months).ok())
            .ok_or_else(|| corrupt("interval"))?;
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            customer_id: row.customer_id,
            site_id: row.site_id,
            product_id: row.product_id,
            description: row.description,
            quantity,
            price_override_minor: row.price_override_minor,
            interval,
            bill_in_advance: row.bill_in_advance,
            start_date: row.start_date,
            end_date: row.end_date,
            status: RecurringStatus::from_str(&row.status)
                .map_err(|_| corrupt("recurring service status"))?,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

pub(super) struct InvoiceRow {
    pub(super) id: Uuid,
    pub(super) team_id: Uuid,
    pub(super) customer_id: Uuid,
    pub(super) site_id: Option<Uuid>,
    pub(super) status: String,
    pub(super) one_off: bool,
    pub(super) issue_date: NaiveDate,
    pub(super) due_date: NaiveDate,
    pub(super) currency: String,
    pub(super) subtotal_minor: i64,
    pub(super) tax_minor: i64,
    pub(super) total_minor: i64,
    pub(super) row_version: i64,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
}

impl TryFrom<InvoiceRow> for Invoice {
    type Error = InvoicingError;

    fn try_from(row: InvoiceRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            customer_id: row.customer_id,
            site_id: row.site_id,
            status: InvoiceStatus::from_str(&row.status).map_err(|_| corrupt("invoice status"))?,
            one_off: row.one_off,
            issue_date: row.issue_date,
            due_date: row.due_date,
            currency: CurrencyCode::parse(&row.currency).map_err(|_| corrupt("currency"))?,
            totals: InvoiceTotals {
                subtotal_minor: row.subtotal_minor,
                tax_minor: row.tax_minor,
                total_minor: row.total_minor,
            },
            row_version: row.row_version,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

pub(super) struct LineRow {
    pub(super) id: Uuid,
    pub(super) team_id: Uuid,
    pub(super) invoice_id: Uuid,
    pub(super) position: i32,
    pub(super) kind: String,
    pub(super) site_id: Option<Uuid>,
    pub(super) recurring_service_id: Option<Uuid>,
    pub(super) period_start: Option<NaiveDate>,
    pub(super) period_end: Option<NaiveDate>,
    pub(super) product_id: Option<Uuid>,
    pub(super) description: String,
    pub(super) quantity_thousandths: Option<i64>,
    pub(super) unit_price_minor: Option<i64>,
    pub(super) tax_rate_id: Option<Uuid>,
    pub(super) tax_basis_points: Option<i32>,
    pub(super) hand_edited: bool,
    pub(super) task_id: Option<Uuid>,
}

impl TryFrom<LineRow> for InvoiceLine {
    type Error = InvoicingError;

    fn try_from(row: LineRow) -> Result<Self, Self::Error> {
        let charge = match (row.quantity_thousandths, row.unit_price_minor) {
            (Some(quantity), Some(unit_price_minor)) => Some(LineCharge {
                quantity: Quantity::from_thousandths(quantity).map_err(|_| corrupt("quantity"))?,
                unit_price_minor,
                tax_rate_id: row.tax_rate_id,
                tax_basis_points: row
                    .tax_basis_points
                    .map(u16::try_from)
                    .transpose()
                    .map_err(|_| corrupt("tax"))?,
            }),
            (None, None) => None,
            _ => return Err(corrupt("line amount")),
        };
        let period = match (row.period_start, row.period_end) {
            (Some(start), Some(end)) => Some(LinePeriod { start, end }),
            (None, None) => None,
            _ => return Err(corrupt("line period")),
        };
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            invoice_id: row.invoice_id,
            position: row.position,
            kind: LineKind::from_str(&row.kind).map_err(|_| corrupt("line kind"))?,
            site_id: row.site_id,
            recurring_service_id: row.recurring_service_id,
            period,
            product_id: row.product_id,
            description: row.description,
            charge,
            hand_edited: row.hand_edited,
            task_id: row.task_id,
        })
    }
}

struct EventRow {
    id: Uuid,
    team_id: Uuid,
    invoice_id: Uuid,
    customer_id: Uuid,
    actor_user_id: Option<String>,
    kind: String,
    line_id: Option<Uuid>,
    row_version: i64,
    created_at: DateTime<Utc>,
}

impl TryFrom<EventRow> for InvoiceEvent {
    type Error = InvoicingError;

    fn try_from(row: EventRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            invoice_id: row.invoice_id,
            customer_id: row.customer_id,
            actor_user_id: row.actor_user_id,
            kind: InvoiceEventKind::from_str(&row.kind).map_err(|_| corrupt("event kind"))?,
            line_id: row.line_id,
            row_version: row.row_version,
            created_at: row.created_at,
        })
    }
}

/// A customer's services, oldest first, through
/// `(team_id, customer_id, created_at, id)`.
#[tracing::instrument(name = "invoicing.db.recurring_services", skip_all, fields(team_id = %team_id, customer_id = %customer_id), err)]
pub(super) async fn recurring_services(
    conn: &mut PgConnection,
    team_id: Uuid,
    customer_id: Uuid,
    limit: i64,
) -> Result<Vec<RecurringService>, InvoicingError> {
    sqlx::query_as!(
        ServiceRow,
        r#"SELECT id, team_id, customer_id, site_id, product_id, description,
                  (quantity * 1000)::bigint AS quantity_thousandths, price_override_minor,
                  interval_months, bill_in_advance, start_date, end_date, status, created_at,
                  updated_at
           FROM invoicing_recurring_services
           WHERE team_id = $1 AND customer_id = $2
           ORDER BY created_at, id
           LIMIT $3"#,
        team_id,
        customer_id,
        limit,
    )
    .fetch_all(conn)
    .await
    .map_err(storage)?
    .into_iter()
    .map(RecurringService::try_from)
    .collect()
}

#[tracing::instrument(name = "invoicing.db.recurring_service", skip_all, fields(team_id = %team_id, recurring_service_id = %id), err)]
pub(super) async fn recurring_service(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<RecurringService>, InvoicingError> {
    sqlx::query_as!(
        ServiceRow,
        r#"SELECT id, team_id, customer_id, site_id, product_id, description,
                  (quantity * 1000)::bigint AS quantity_thousandths, price_override_minor,
                  interval_months, bill_in_advance, start_date, end_date, status, created_at,
                  updated_at
           FROM invoicing_recurring_services
           WHERE id = $1 AND team_id = $2"#,
        id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(RecurringService::try_from)
    .transpose()
}

/// One page of invoices, newest issue date first. Each filter shape walks
/// its own index: one customer's `(customer_id, issue_date DESC, id DESC)`,
/// a status's `(team_id, status, issue_date DESC, id DESC)`, or the team's
/// `(team_id, issue_date DESC, id DESC)`. The issue date narrows the walk as
/// a range that is open when no date is asked for.
#[tracing::instrument(name = "invoicing.db.invoices", skip_all, fields(team_id = %team_id, rows = tracing::field::Empty), err)]
pub(super) async fn invoices(
    pool: &PgPool,
    team_id: Uuid,
    query: &InvoiceQuery,
) -> Result<InvoicePage, InvoicingError> {
    let status: Option<&'static str> = query.status.map(Into::into);
    let (after_date, after_id) = match &query.after {
        Some(cursor) => (Some(cursor.issue_date), Some(cursor.id)),
        None => (None, None),
    };
    let limit = i64::from(query.limit) + 1;
    let mut tx = pool.begin().await.map_err(storage)?;
    // Its cost grows with the team's invoices, and the pool sets no timeout.
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    let rows = match (query.customer_id, status) {
        (Some(customer_id), status) => {
            sqlx::query_as!(
                InvoiceRow,
                r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date,
                          due_date, currency, subtotal_minor, tax_minor, total_minor,
                          row_version, created_at, updated_at
                   FROM invoicing_invoices
                   WHERE customer_id = $1 AND team_id = $2
                     AND ($3::text IS NULL OR status = $3)
                     AND issue_date >= COALESCE($4::date, '-infinity')
                     AND issue_date <= COALESCE($5::date, 'infinity')
                     AND (issue_date, id) < (COALESCE($6::date, 'infinity'),
                                             COALESCE($7::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
                   ORDER BY issue_date DESC, id DESC
                   LIMIT $8"#,
                customer_id,
                team_id,
                status,
                query.issued_from,
                query.issued_to,
                after_date,
                after_id,
                limit,
            )
            .fetch_all(&mut *tx)
            .await
        }
        (None, Some(status)) => {
            sqlx::query_as!(
                InvoiceRow,
                r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date,
                          due_date, currency, subtotal_minor, tax_minor, total_minor,
                          row_version, created_at, updated_at
                   FROM invoicing_invoices
                   WHERE team_id = $1 AND status = $2
                     AND issue_date >= COALESCE($3::date, '-infinity')
                     AND issue_date <= COALESCE($4::date, 'infinity')
                     AND (issue_date, id) < (COALESCE($5::date, 'infinity'),
                                             COALESCE($6::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
                   ORDER BY issue_date DESC, id DESC
                   LIMIT $7"#,
                team_id,
                status,
                query.issued_from,
                query.issued_to,
                after_date,
                after_id,
                limit,
            )
            .fetch_all(&mut *tx)
            .await
        }
        (None, None) => {
            sqlx::query_as!(
                InvoiceRow,
                r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date,
                          due_date, currency, subtotal_minor, tax_minor, total_minor,
                          row_version, created_at, updated_at
                   FROM invoicing_invoices
                   WHERE team_id = $1
                     AND issue_date >= COALESCE($2::date, '-infinity')
                     AND issue_date <= COALESCE($3::date, 'infinity')
                     AND (issue_date, id) < (COALESCE($4::date, 'infinity'),
                                             COALESCE($5::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
                   ORDER BY issue_date DESC, id DESC
                   LIMIT $6"#,
                team_id,
                query.issued_from,
                query.issued_to,
                after_date,
                after_id,
                limit,
            )
            .fetch_all(&mut *tx)
            .await
        }
    }
    .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(rows.len()).unwrap_or(i64::MAX));

    let has_more = rows.len() > usize::from(query.limit);
    let invoices = rows
        .into_iter()
        .take(usize::from(query.limit))
        .map(Invoice::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let next = invoices
        .last()
        .filter(|_| has_more)
        .map(|last| InvoiceCursor {
            issue_date: last.issue_date,
            id: last.id,
        });
    Ok(InvoicePage { invoices, next })
}

#[tracing::instrument(name = "invoicing.db.invoice", skip_all, fields(team_id = %team_id, invoice_id = %id), err)]
pub(super) async fn invoice(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<Invoice>, InvoicingError> {
    sqlx::query_as!(
        InvoiceRow,
        r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date, due_date,
                  currency, subtotal_minor, tax_minor, total_minor, row_version, created_at,
                  updated_at
           FROM invoicing_invoices
           WHERE id = $1 AND team_id = $2"#,
        id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(Invoice::try_from)
    .transpose()
}

/// Through the open-draft unique index, which folds "no site" the same way.
#[tracing::instrument(name = "invoicing.db.open_draft", skip_all, fields(team_id = %team_id, customer_id = %customer_id), err)]
pub(super) async fn open_draft(
    pool: &PgPool,
    team_id: Uuid,
    customer_id: Uuid,
    site_id: Option<Uuid>,
    issue_date: NaiveDate,
) -> Result<Option<Invoice>, InvoicingError> {
    sqlx::query_as!(
        InvoiceRow,
        r#"SELECT id, team_id, customer_id, site_id, status, one_off, issue_date, due_date,
                  currency, subtotal_minor, tax_minor, total_minor, row_version, created_at,
                  updated_at
           FROM invoicing_invoices
           WHERE customer_id = $1
             AND COALESCE(site_id, '00000000-0000-0000-0000-000000000000'::uuid)
                 = COALESCE($2::uuid, '00000000-0000-0000-0000-000000000000'::uuid)
             AND issue_date = $3
             AND status = 'draft' AND NOT one_off
             AND team_id = $4"#,
        customer_id,
        site_id,
        issue_date,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(Invoice::try_from)
    .transpose()
}

/// An invoice's lines in order, through `(invoice_id, position, id)`.
#[tracing::instrument(name = "invoicing.db.invoice_lines", skip_all, fields(team_id = %team_id, invoice_id = %invoice_id, rows = tracing::field::Empty), err)]
pub(super) async fn invoice_lines(
    conn: &mut PgConnection,
    team_id: Uuid,
    invoice_id: Uuid,
    limit: i64,
) -> Result<Vec<InvoiceLine>, InvoicingError> {
    let rows = sqlx::query_as!(
        LineRow,
        r#"SELECT id, team_id, invoice_id, position, kind, site_id, recurring_service_id,
                  period_start, period_end, product_id, description,
                  (quantity * 1000)::bigint AS quantity_thousandths, unit_price_minor,
                  tax_rate_id, tax_basis_points, hand_edited, task_id
           FROM invoicing_invoice_lines
           WHERE invoice_id = $1 AND team_id = $2
           ORDER BY position, id
           LIMIT $3"#,
        invoice_id,
        team_id,
        limit,
    )
    .fetch_all(conn)
    .await
    .map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(rows.len()).unwrap_or(i64::MAX));
    rows.into_iter().map(InvoiceLine::try_from).collect()
}

/// An invoice's trail, newest first, through
/// `(invoice_id, created_at DESC, id DESC)`.
#[tracing::instrument(name = "invoicing.db.invoice_events", skip_all, fields(team_id = %team_id, invoice_id = %invoice_id), err)]
pub(super) async fn invoice_events(
    pool: &PgPool,
    team_id: Uuid,
    invoice_id: Uuid,
    limit: i64,
) -> Result<Vec<InvoiceEvent>, InvoicingError> {
    sqlx::query_as!(
        EventRow,
        r#"SELECT id, team_id, invoice_id, customer_id, actor_user_id, kind, line_id,
                  row_version, created_at
           FROM invoicing_events
           WHERE invoice_id = $1 AND team_id = $2
           ORDER BY created_at DESC, id DESC
           LIMIT $3"#,
        invoice_id,
        team_id,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(storage)?
    .into_iter()
    .map(InvoiceEvent::try_from)
    .collect()
}

/// Teams with invoicing on, by id: one row per team.
#[tracing::instrument(name = "invoicing.db.drafting_teams", skip_all, fields(rows = tracing::field::Empty), err)]
pub(super) async fn drafting_teams(
    pool: &PgPool,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, InvoicingError> {
    let teams = sqlx::query_scalar!(
        r#"SELECT team_id
           FROM team_invoicing_settings
           WHERE enabled
             AND team_id > COALESCE($1::uuid, '00000000-0000-0000-0000-000000000000')
           ORDER BY team_id
           LIMIT $2"#,
        after,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(teams.len()).unwrap_or(i64::MAX));
    Ok(teams)
}

/// A team's active customers with an active service, by id: the customers'
/// `(team_id, id)` key, each probed in the services' customer index.
#[tracing::instrument(name = "invoicing.db.drafting_customers", skip_all, fields(team_id = %team_id, rows = tracing::field::Empty), err)]
pub(super) async fn drafting_customers(
    pool: &PgPool,
    team_id: Uuid,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, InvoicingError> {
    let mut tx = pool.begin().await.map_err(storage)?;
    // Its cost grows with the team's invoices, and the pool sets no timeout.
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    let customers = sqlx::query_scalar!(
        r#"SELECT c.id
           FROM invoicing_customers c
           WHERE c.team_id = $1
             AND c.id > COALESCE($2::uuid, '00000000-0000-0000-0000-000000000000')
             AND c.status = 'active'
             AND EXISTS (
                 SELECT 1 FROM invoicing_recurring_services s
                 WHERE s.team_id = c.team_id AND s.customer_id = c.id AND s.status = 'active'
             )
           ORDER BY c.id
           LIMIT $3"#,
        team_id,
        after,
        limit,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(customers.len()).unwrap_or(i64::MAX));
    Ok(customers)
}

/// Append to the audit trail.
#[tracing::instrument(name = "invoicing.db.insert_event", skip_all, fields(team_id = %event.team_id, invoice_id = %event.invoice_id), err)]
pub(super) async fn insert_event(
    conn: &mut PgConnection,
    event: &InvoiceEvent,
) -> Result<(), InvoicingError> {
    let kind: &'static str = event.kind.into();
    sqlx::query!(
        r#"INSERT INTO invoicing_events (
               id, team_id, invoice_id, customer_id, actor_user_id, kind, line_id, row_version,
               created_at
           )
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
        event.id,
        event.team_id,
        event.invoice_id,
        event.customer_id,
        event.actor_user_id,
        kind,
        event.line_id,
        event.row_version,
        event.created_at,
    )
    .execute(conn)
    .await
    .map_err(storage)?;
    Ok(())
}

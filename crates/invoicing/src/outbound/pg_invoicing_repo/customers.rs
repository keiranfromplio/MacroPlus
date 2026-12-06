//! `invoicing_customers`, `invoicing_customer_sites` and
//! `invoicing_customer_prices`.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{Violation, corrupt, storage, violation};
use crate::domain::{
    models::{
        Customer, CustomerCursor, CustomerPage, CustomerPrice, CustomerQuery, CustomerSite,
        CustomerStatus, DueDay, InvoicingError,
    },
    ports::Apply,
};

struct CustomerRow {
    id: Uuid,
    team_id: Uuid,
    company_id: Uuid,
    billing_email_to: Vec<String>,
    billing_email_cc: Vec<String>,
    billing_address: Option<String>,
    tax_number: Option<String>,
    due_day: Option<i16>,
    invoice_per_site: bool,
    status: String,
    xero_contact_id: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<CustomerRow> for Customer {
    type Error = InvoicingError;

    fn try_from(row: CustomerRow) -> Result<Self, Self::Error> {
        let due_day = row
            .due_day
            .map(|day| {
                u8::try_from(day)
                    .ok()
                    .and_then(|day| DueDay::new(day).ok())
                    .ok_or_else(|| corrupt("due day"))
            })
            .transpose()?;
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            company_id: row.company_id,
            billing_email_to: row.billing_email_to,
            billing_email_cc: row.billing_email_cc,
            billing_address: row.billing_address,
            tax_number: row.tax_number,
            due_day,
            invoice_per_site: row.invoice_per_site,
            status: CustomerStatus::from_str(&row.status)
                .map_err(|_| corrupt("customer status"))?,
            xero_contact_id: row.xero_contact_id,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

/// The team's customers, newest first, one page after the cursor, through
/// `(team_id, created_at DESC, id DESC)`.
#[tracing::instrument(name = "invoicing.db.customers", skip_all, fields(team_id = %team_id, rows = tracing::field::Empty), err)]
pub(super) async fn customers(
    pool: &PgPool,
    team_id: Uuid,
    query: &CustomerQuery,
) -> Result<CustomerPage, InvoicingError> {
    let status: Option<&'static str> = query.status.map(Into::into);
    let (after_created, after_id) = match &query.after {
        Some(cursor) => (Some(cursor.created_at), Some(cursor.id)),
        None => (None, None),
    };
    let mut tx = pool.begin().await.map_err(storage)?;
    // Its cost grows with the team's customers, and the pool sets no timeout.
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    let rows = sqlx::query_as!(
        CustomerRow,
        r#"SELECT id, team_id, company_id, billing_email_to, billing_email_cc, billing_address,
                  tax_number, due_day, invoice_per_site, status, xero_contact_id, created_at,
                  updated_at
           FROM invoicing_customers
           WHERE team_id = $1
             AND (created_at, id) < (COALESCE($2::timestamptz, 'infinity'),
                                     COALESCE($3::uuid, 'ffffffff-ffff-ffff-ffff-ffffffffffff'))
             AND ($4::text IS NULL OR status = $4)
             AND ($6::uuid[] IS NULL OR company_id = ANY($6))
           ORDER BY created_at DESC, id DESC
           LIMIT $5"#,
        team_id,
        after_created,
        after_id,
        status,
        i64::from(query.limit) + 1,
        query.company_ids.as_deref(),
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(rows.len()).unwrap_or(i64::MAX));

    let has_more = rows.len() > usize::from(query.limit);
    let customers = rows
        .into_iter()
        .take(usize::from(query.limit))
        .map(Customer::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let next = customers
        .last()
        .filter(|_| has_more)
        .map(|last| CustomerCursor {
            created_at: last.created_at,
            id: last.id,
        });
    Ok(CustomerPage { customers, next })
}

#[tracing::instrument(name = "invoicing.db.customer_company_ids", skip_all, fields(team_id = %team_id, rows = tracing::field::Empty), err)]
pub(super) async fn customer_company_ids(
    pool: &PgPool,
    team_id: Uuid,
    status: Option<CustomerStatus>,
    limit: u16,
) -> Result<Vec<Uuid>, InvoicingError> {
    let status: Option<&'static str> = status.map(Into::into);
    let ids = sqlx::query_scalar!(
        r#"SELECT company_id
           FROM invoicing_customers
           WHERE team_id = $1 AND ($2::text IS NULL OR status = $2)
           ORDER BY created_at DESC, id DESC
           LIMIT $3"#,
        team_id,
        status,
        i64::from(limit),
    )
    .fetch_all(pool)
    .await
    .map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(ids.len()).unwrap_or(i64::MAX));
    Ok(ids)
}

#[tracing::instrument(name = "invoicing.db.customer", skip_all, fields(team_id = %team_id, customer_id = %id), err)]
pub(super) async fn customer(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<Customer>, InvoicingError> {
    sqlx::query_as!(
        CustomerRow,
        r#"SELECT id, team_id, company_id, billing_email_to, billing_email_cc, billing_address,
                  tax_number, due_day, invoice_per_site, status, xero_contact_id, created_at,
                  updated_at
           FROM invoicing_customers
           WHERE id = $1 AND team_id = $2"#,
        id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(Customer::try_from)
    .transpose()
}

#[tracing::instrument(name = "invoicing.db.customer_for_company", skip_all, fields(team_id = %team_id, company_id = %company_id), err)]
pub(super) async fn customer_for_company(
    pool: &PgPool,
    team_id: Uuid,
    company_id: Uuid,
) -> Result<Option<Customer>, InvoicingError> {
    sqlx::query_as!(
        CustomerRow,
        r#"SELECT id, team_id, company_id, billing_email_to, billing_email_cc, billing_address,
                  tax_number, due_day, invoice_per_site, status, xero_contact_id, created_at,
                  updated_at
           FROM invoicing_customers
           WHERE company_id = $1 AND team_id = $2"#,
        company_id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(Customer::try_from)
    .transpose()
}

/// A second profile for the same company is refused by its unique key, so
/// two people setting one up at once get one profile.
#[tracing::instrument(name = "invoicing.db.insert_customer", skip_all, fields(team_id = %customer.team_id, customer_id = %customer.id, company_id = %customer.company_id), err)]
pub(super) async fn insert_customer(
    pool: &PgPool,
    customer: Customer,
) -> Result<Customer, InvoicingError> {
    let status: &'static str = customer.status.into();
    sqlx::query_as!(
        CustomerRow,
        r#"INSERT INTO invoicing_customers (
               id, team_id, company_id, billing_email_to, billing_email_cc, billing_address,
               tax_number, due_day, invoice_per_site, status, xero_contact_id
           )
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
           RETURNING id, team_id, company_id, billing_email_to, billing_email_cc,
                     billing_address, tax_number, due_day, invoice_per_site, status,
                     xero_contact_id, created_at, updated_at"#,
        customer.id,
        customer.team_id,
        customer.company_id,
        &customer.billing_email_to,
        &customer.billing_email_cc,
        customer.billing_address,
        customer.tax_number,
        customer.due_day.map(|day| i16::from(day.get())),
        customer.invoice_per_site,
        status,
        customer.xero_contact_id,
    )
    .fetch_one(pool)
    .await
    .map_err(|error| match violation(&error) {
        Some(Violation::Unique) => {
            InvoicingError::Conflict("this company already has a billing profile".into())
        }
        // The company was deleted after the access check.
        Some(Violation::ForeignKey) => InvoicingError::NotFound("company"),
        _ => storage(error),
    })?
    .try_into()
}

#[tracing::instrument(name = "invoicing.db.update_customer", skip_all, fields(team_id = %team_id, customer_id = %id), err)]
pub(super) async fn update_customer(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
    apply: impl Apply<Customer>,
) -> Result<Customer, InvoicingError> {
    let mut tx = pool.begin().await.map_err(storage)?;
    let current: Customer = sqlx::query_as!(
        CustomerRow,
        r#"SELECT id, team_id, company_id, billing_email_to, billing_email_cc, billing_address,
                  tax_number, due_day, invoice_per_site, status, xero_contact_id, created_at,
                  updated_at
           FROM invoicing_customers
           WHERE id = $1 AND team_id = $2
           FOR UPDATE"#,
        id,
        team_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?
    .ok_or(InvoicingError::NotFound("customer"))?
    .try_into()?;
    let next = apply(current)?;
    let status: &'static str = next.status.into();
    let row = sqlx::query_as!(
        CustomerRow,
        r#"UPDATE invoicing_customers SET
               billing_email_to = $3, billing_email_cc = $4, billing_address = $5,
               tax_number = $6, due_day = $7, invoice_per_site = $8, status = $9,
               xero_contact_id = $10, updated_at = now()
           WHERE id = $1 AND team_id = $2
           RETURNING id, team_id, company_id, billing_email_to, billing_email_cc,
                     billing_address, tax_number, due_day, invoice_per_site, status,
                     xero_contact_id, created_at, updated_at"#,
        id,
        team_id,
        &next.billing_email_to,
        &next.billing_email_cc,
        next.billing_address,
        next.tax_number,
        next.due_day.map(|day| i16::from(day.get())),
        next.invoice_per_site,
        status,
        next.xero_contact_id,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    row.try_into()
}

struct SiteRow {
    id: Uuid,
    team_id: Uuid,
    customer_id: Uuid,
    name: String,
    address: Option<String>,
    billing_email_to: Option<Vec<String>>,
    billing_email_cc: Option<Vec<String>>,
    updated_at: DateTime<Utc>,
}

impl From<SiteRow> for CustomerSite {
    fn from(row: SiteRow) -> Self {
        Self {
            id: row.id,
            team_id: row.team_id,
            customer_id: row.customer_id,
            name: row.name,
            address: row.address,
            billing_email_to: row.billing_email_to,
            billing_email_cc: row.billing_email_cc,
            updated_at: row.updated_at,
        }
    }
}

fn site_write(error: sqlx::Error) -> InvoicingError {
    match violation(&error) {
        Some(Violation::Unique) => {
            InvoicingError::Conflict("this customer already has a site with this name".into())
        }
        Some(Violation::ForeignKey) => InvoicingError::NotFound("customer"),
        _ => storage(error),
    }
}

#[tracing::instrument(name = "invoicing.db.sites", skip_all, fields(team_id = %team_id, customer_id = %customer_id), err)]
pub(super) async fn sites(
    pool: &PgPool,
    team_id: Uuid,
    customer_id: Uuid,
    limit: i64,
) -> Result<Vec<CustomerSite>, InvoicingError> {
    let rows = sqlx::query_as!(
        SiteRow,
        r#"SELECT id, team_id, customer_id, name, address, billing_email_to, billing_email_cc,
                  updated_at
           FROM invoicing_customer_sites
           WHERE customer_id = $1 AND team_id = $2
           ORDER BY lower(name)
           LIMIT $3"#,
        customer_id,
        team_id,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(storage)?;
    Ok(rows.into_iter().map(CustomerSite::from).collect())
}

#[tracing::instrument(name = "invoicing.db.insert_site", skip_all, fields(team_id = %site.team_id, customer_id = %site.customer_id, site_id = %site.id), err)]
pub(super) async fn insert_site(
    pool: &PgPool,
    site: CustomerSite,
) -> Result<CustomerSite, InvoicingError> {
    let row = sqlx::query_as!(
        SiteRow,
        r#"INSERT INTO invoicing_customer_sites (
               id, team_id, customer_id, name, address, billing_email_to, billing_email_cc
           )
           VALUES ($1, $2, $3, $4, $5, $6, $7)
           RETURNING id, team_id, customer_id, name, address, billing_email_to,
                     billing_email_cc, updated_at"#,
        site.id,
        site.team_id,
        site.customer_id,
        site.name,
        site.address,
        site.billing_email_to.as_deref(),
        site.billing_email_cc.as_deref(),
    )
    .fetch_one(pool)
    .await
    .map_err(site_write)?;
    Ok(row.into())
}

#[tracing::instrument(name = "invoicing.db.update_site", skip_all, fields(team_id = %team_id, site_id = %id), err)]
pub(super) async fn update_site(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
    apply: impl Apply<CustomerSite>,
) -> Result<CustomerSite, InvoicingError> {
    let mut tx = pool.begin().await.map_err(storage)?;
    let current: CustomerSite = sqlx::query_as!(
        SiteRow,
        r#"SELECT id, team_id, customer_id, name, address, billing_email_to, billing_email_cc,
                  updated_at
           FROM invoicing_customer_sites
           WHERE id = $1 AND team_id = $2
           FOR UPDATE"#,
        id,
        team_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?
    .ok_or(InvoicingError::NotFound("site"))?
    .into();
    let next = apply(current)?;
    let row = sqlx::query_as!(
        SiteRow,
        r#"UPDATE invoicing_customer_sites SET
               name = $3, address = $4, billing_email_to = $5, billing_email_cc = $6,
               updated_at = now()
           WHERE id = $1 AND team_id = $2
           RETURNING id, team_id, customer_id, name, address, billing_email_to,
                     billing_email_cc, updated_at"#,
        id,
        team_id,
        next.name,
        next.address,
        next.billing_email_to.as_deref(),
        next.billing_email_cc.as_deref(),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(site_write)?;
    tx.commit().await.map_err(storage)?;
    Ok(row.into())
}

/// The customer's sites, own prices and recurring services go with it
/// (`ON DELETE CASCADE`); a customer with invoices is a conflict.
#[tracing::instrument(name = "invoicing.db.delete_customer", skip_all, fields(team_id = %team_id, customer_id = %id), err)]
pub(super) async fn delete_customer(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<(), InvoicingError> {
    let deleted = sqlx::query!(
        "DELETE FROM invoicing_customers WHERE id = $1 AND team_id = $2",
        id,
        team_id,
    )
    .execute(pool)
    .await
    .map_err(|error| match violation(&error) {
        Some(Violation::ForeignKey) => {
            InvoicingError::Conflict("this customer has invoices; set it inactive instead".into())
        }
        _ => storage(error),
    })?;
    if deleted.rows_affected() == 0 {
        return Err(InvoicingError::NotFound("customer"));
    }
    Ok(())
}

#[tracing::instrument(name = "invoicing.db.delete_site", skip_all, fields(team_id = %team_id, site_id = %id), err)]
pub(super) async fn delete_site(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<(), InvoicingError> {
    let deleted = sqlx::query!(
        "DELETE FROM invoicing_customer_sites WHERE id = $1 AND team_id = $2",
        id,
        team_id,
    )
    .execute(pool)
    .await
    .map_err(|error| match violation(&error) {
        Some(Violation::ForeignKey) => {
            InvoicingError::Conflict("this site is on invoices or recurring services".into())
        }
        _ => storage(error),
    })?;
    if deleted.rows_affected() == 0 {
        return Err(InvoicingError::NotFound("site"));
    }
    Ok(())
}

#[tracing::instrument(name = "invoicing.db.customer_prices", skip_all, fields(team_id = %team_id, customer_id = %customer_id), err)]
pub(super) async fn customer_prices(
    pool: &PgPool,
    team_id: Uuid,
    customer_id: Uuid,
    limit: i64,
) -> Result<Vec<CustomerPrice>, InvoicingError> {
    sqlx::query_as!(
        CustomerPrice,
        r#"SELECT team_id, customer_id, product_id, price_minor, updated_at
           FROM invoicing_customer_prices
           WHERE customer_id = $1 AND team_id = $2
           ORDER BY product_id
           LIMIT $3"#,
        customer_id,
        team_id,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(storage)
}

#[tracing::instrument(name = "invoicing.db.customer_price", skip_all, fields(team_id = %team_id, customer_id = %customer_id, product_id = %product_id), err)]
pub(super) async fn customer_price(
    pool: &PgPool,
    team_id: Uuid,
    customer_id: Uuid,
    product_id: Uuid,
) -> Result<Option<CustomerPrice>, InvoicingError> {
    sqlx::query_as!(
        CustomerPrice,
        r#"SELECT team_id, customer_id, product_id, price_minor, updated_at
           FROM invoicing_customer_prices
           WHERE customer_id = $1 AND product_id = $2 AND team_id = $3"#,
        customer_id,
        product_id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)
}

/// Insert or replace; safe to repeat. The composite foreign keys refuse a
/// customer or product of another team.
#[tracing::instrument(name = "invoicing.db.set_customer_price", skip_all, fields(team_id = %price.team_id, customer_id = %price.customer_id, product_id = %price.product_id), err)]
pub(super) async fn set_customer_price(
    pool: &PgPool,
    price: CustomerPrice,
) -> Result<CustomerPrice, InvoicingError> {
    sqlx::query_as!(
        CustomerPrice,
        r#"INSERT INTO invoicing_customer_prices (team_id, customer_id, product_id, price_minor)
           VALUES ($1, $2, $3, $4)
           ON CONFLICT (customer_id, product_id)
           DO UPDATE SET price_minor = EXCLUDED.price_minor, updated_at = now()
           RETURNING team_id, customer_id, product_id, price_minor, updated_at"#,
        price.team_id,
        price.customer_id,
        price.product_id,
        price.price_minor,
    )
    .fetch_one(pool)
    .await
    .map_err(|error| match violation(&error) {
        Some(Violation::ForeignKey) => InvoicingError::NotFound("customer or product"),
        _ => storage(error),
    })
}

#[tracing::instrument(name = "invoicing.db.remove_customer_price", skip_all, fields(team_id = %team_id, customer_id = %customer_id, product_id = %product_id), err)]
pub(super) async fn remove_customer_price(
    pool: &PgPool,
    team_id: Uuid,
    customer_id: Uuid,
    product_id: Uuid,
) -> Result<bool, InvoicingError> {
    let deleted = sqlx::query!(
        r#"DELETE FROM invoicing_customer_prices
           WHERE customer_id = $1 AND product_id = $2 AND team_id = $3"#,
        customer_id,
        product_id,
        team_id,
    )
    .execute(pool)
    .await
    .map_err(storage)?;
    Ok(deleted.rows_affected() > 0)
}

/// Lock a customer for a drafting change.
#[tracing::instrument(name = "invoicing.db.lock_customer", skip_all, fields(team_id = %team_id, customer_id = %id), err)]
pub(super) async fn lock_customer(
    conn: &mut PgConnection,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<Customer>, InvoicingError> {
    sqlx::query_as!(
        CustomerRow,
        r#"SELECT id, team_id, company_id, billing_email_to, billing_email_cc, billing_address,
                  tax_number, due_day, invoice_per_site, status, xero_contact_id, created_at,
                  updated_at
           FROM invoicing_customers
           WHERE id = $1 AND team_id = $2
           FOR UPDATE"#,
        id,
        team_id,
    )
    .fetch_optional(conn)
    .await
    .map_err(storage)?
    .map(Customer::try_from)
    .transpose()
}

#[tracing::instrument(name = "invoicing.db.site", skip_all, fields(team_id = %team_id, site_id = %id), err)]
pub(super) async fn site(
    conn: &mut PgConnection,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<CustomerSite>, InvoicingError> {
    let row = sqlx::query_as!(
        SiteRow,
        r#"SELECT id, team_id, customer_id, name, address, billing_email_to, billing_email_cc,
                  updated_at
           FROM invoicing_customer_sites
           WHERE id = $1 AND team_id = $2"#,
        id,
        team_id,
    )
    .fetch_optional(conn)
    .await
    .map_err(storage)?;
    Ok(row.map(CustomerSite::from))
}

/// A customer's own prices for `product_ids`, inside a transaction.
#[tracing::instrument(name = "invoicing.db.customer_prices_for", skip_all, fields(team_id = %team_id, customer_id = %customer_id, count = product_ids.len()), err)]
pub(super) async fn customer_prices_for(
    conn: &mut PgConnection,
    team_id: Uuid,
    customer_id: Uuid,
    product_ids: &[Uuid],
) -> Result<Vec<CustomerPrice>, InvoicingError> {
    sqlx::query_as!(
        CustomerPrice,
        r#"SELECT team_id, customer_id, product_id, price_minor, updated_at
           FROM invoicing_customer_prices
           WHERE customer_id = $1 AND product_id = ANY($2) AND team_id = $3"#,
        customer_id,
        product_ids,
        team_id,
    )
    .fetch_all(conn)
    .await
    .map_err(storage)
}

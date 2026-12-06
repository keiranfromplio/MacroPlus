//! `invoicing_tax_rates` and `invoicing_products`.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{Violation, corrupt, storage, violation};
use crate::domain::{
    models::{
        InvoicingError, Product, ProductCursor, ProductKind, ProductPage, ProductQuery, TaxRate,
    },
    ports::Apply,
};

struct TaxRateRow {
    id: Uuid,
    team_id: Uuid,
    name: String,
    rate_basis_points: i32,
    xero_tax_type: Option<String>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<TaxRateRow> for TaxRate {
    type Error = InvoicingError;

    fn try_from(row: TaxRateRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            name: row.name,
            rate_basis_points: u16::try_from(row.rate_basis_points)
                .map_err(|_| corrupt("tax rate"))?,
            xero_tax_type: row.xero_tax_type,
            updated_at: row.updated_at,
        })
    }
}

fn duplicate_tax_rate(error: sqlx::Error) -> InvoicingError {
    match violation(&error) {
        Some(Violation::Unique) => {
            InvoicingError::Conflict("a tax rate with this name already exists".into())
        }
        _ => storage(error),
    }
}

#[tracing::instrument(name = "invoicing.db.tax_rates", skip_all, fields(team_id = %team_id), err)]
pub(super) async fn tax_rates(
    pool: &PgPool,
    team_id: Uuid,
    limit: i64,
) -> Result<Vec<TaxRate>, InvoicingError> {
    sqlx::query_as!(
        TaxRateRow,
        r#"SELECT id, team_id, name, rate_basis_points, xero_tax_type, updated_at
           FROM invoicing_tax_rates
           WHERE team_id = $1
           ORDER BY lower(name)
           LIMIT $2"#,
        team_id,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(storage)?
    .into_iter()
    .map(TaxRate::try_from)
    .collect()
}

#[tracing::instrument(name = "invoicing.db.tax_rate", skip_all, fields(team_id = %team_id, tax_rate_id = %id), err)]
pub(super) async fn tax_rate(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<TaxRate>, InvoicingError> {
    sqlx::query_as!(
        TaxRateRow,
        r#"SELECT id, team_id, name, rate_basis_points, xero_tax_type, updated_at
           FROM invoicing_tax_rates
           WHERE id = $1 AND team_id = $2"#,
        id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(TaxRate::try_from)
    .transpose()
}

#[tracing::instrument(name = "invoicing.db.insert_tax_rate", skip_all, fields(team_id = %rate.team_id, tax_rate_id = %rate.id), err)]
pub(super) async fn insert_tax_rate(
    pool: &PgPool,
    rate: TaxRate,
) -> Result<TaxRate, InvoicingError> {
    sqlx::query_as!(
        TaxRateRow,
        r#"INSERT INTO invoicing_tax_rates (id, team_id, name, rate_basis_points, xero_tax_type)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id, team_id, name, rate_basis_points, xero_tax_type, updated_at"#,
        rate.id,
        rate.team_id,
        rate.name,
        i32::from(rate.rate_basis_points),
        rate.xero_tax_type,
    )
    .fetch_one(pool)
    .await
    .map_err(duplicate_tax_rate)?
    .try_into()
}

#[tracing::instrument(name = "invoicing.db.update_tax_rate", skip_all, fields(team_id = %team_id, tax_rate_id = %id), err)]
pub(super) async fn update_tax_rate(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
    apply: impl Apply<TaxRate>,
) -> Result<TaxRate, InvoicingError> {
    let mut tx = pool.begin().await.map_err(storage)?;
    let current: TaxRate = sqlx::query_as!(
        TaxRateRow,
        r#"SELECT id, team_id, name, rate_basis_points, xero_tax_type, updated_at
           FROM invoicing_tax_rates
           WHERE id = $1 AND team_id = $2
           FOR UPDATE"#,
        id,
        team_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?
    .ok_or(InvoicingError::NotFound("tax rate"))?
    .try_into()?;
    let next = apply(current)?;
    let row = sqlx::query_as!(
        TaxRateRow,
        r#"UPDATE invoicing_tax_rates
           SET name = $3, rate_basis_points = $4, xero_tax_type = $5, updated_at = now()
           WHERE id = $1 AND team_id = $2
           RETURNING id, team_id, name, rate_basis_points, xero_tax_type, updated_at"#,
        id,
        team_id,
        next.name,
        i32::from(next.rate_basis_points),
        next.xero_tax_type,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(duplicate_tax_rate)?;
    tx.commit().await.map_err(storage)?;
    row.try_into()
}

/// A rate that a product or the team's default uses is refused by their
/// foreign keys.
#[tracing::instrument(name = "invoicing.db.delete_tax_rate", skip_all, fields(team_id = %team_id, tax_rate_id = %id), err)]
pub(super) async fn delete_tax_rate(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<(), InvoicingError> {
    let deleted = sqlx::query!(
        "DELETE FROM invoicing_tax_rates WHERE id = $1 AND team_id = $2",
        id,
        team_id,
    )
    .execute(pool)
    .await
    .map_err(|error| match violation(&error) {
        Some(Violation::ForeignKey) => InvoicingError::Conflict(
            "this tax rate is in use by a product or as the default".into(),
        ),
        _ => storage(error),
    })?;
    if deleted.rows_affected() == 0 {
        return Err(InvoicingError::NotFound("tax rate"));
    }
    Ok(())
}

struct ProductRow {
    id: Uuid,
    team_id: Uuid,
    kind: String,
    sku: Option<String>,
    name: String,
    unit: Option<String>,
    default_price_minor: i64,
    cost_minor: Option<i64>,
    tax_rate_id: Option<Uuid>,
    default_interval_months: Option<i16>,
    default_bill_in_advance: bool,
    stock_tracked: bool,
    serialised: bool,
    xero_account_code: Option<String>,
    xero_item_code: Option<String>,
    archived_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<ProductRow> for Product {
    type Error = InvoicingError;

    fn try_from(row: ProductRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            team_id: row.team_id,
            kind: ProductKind::from_str(&row.kind).map_err(|_| corrupt("product kind"))?,
            sku: row.sku,
            name: row.name,
            unit: row.unit,
            default_price_minor: row.default_price_minor,
            cost_minor: row.cost_minor,
            tax_rate_id: row.tax_rate_id,
            default_interval_months: row
                .default_interval_months
                .map(u8::try_from)
                .transpose()
                .map_err(|_| corrupt("interval"))?,
            default_bill_in_advance: row.default_bill_in_advance,
            stock_tracked: row.stock_tracked,
            serialised: row.serialised,
            xero_account_code: row.xero_account_code,
            xero_item_code: row.xero_item_code,
            archived_at: row.archived_at,
            updated_at: row.updated_at,
        })
    }
}

/// A product write's constraint failure as the caller can fix it.
fn product_write(error: sqlx::Error) -> InvoicingError {
    match violation(&error) {
        Some(Violation::Unique) => {
            InvoicingError::Conflict("a product with this SKU already exists".into())
        }
        // The tax rate was deleted after the service checked it.
        Some(Violation::ForeignKey) => InvoicingError::NotFound("tax rate"),
        _ => storage(error),
    }
}

/// The catalogue by name, one page after the cursor. The index
/// `(team_id, lower(name), id)` serves the order and the keyset; the search
/// and the archived filter remove rows from that one team's walk.
#[tracing::instrument(name = "invoicing.db.products", skip_all, fields(team_id = %team_id, rows = tracing::field::Empty), err)]
pub(super) async fn products(
    pool: &PgPool,
    team_id: Uuid,
    query: &ProductQuery,
) -> Result<ProductPage, InvoicingError> {
    let limit = i64::from(query.limit);
    let (after_name, after_id) = match &query.after {
        Some(cursor) => (Some(cursor.name_key.as_str()), Some(cursor.id)),
        None => (None, None),
    };
    // A `LIKE` pattern matching the search literally.
    let pattern = query.search.as_ref().map(|search| {
        let escaped = search
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        format!("%{escaped}%")
    });

    let mut tx = pool.begin().await.map_err(storage)?;
    // Its cost grows with the team's catalogue, and the pool sets no timeout.
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    let rows = sqlx::query!(
        r#"SELECT id, team_id, kind, sku, name, unit, default_price_minor, cost_minor,
                  tax_rate_id, default_interval_months, default_bill_in_advance, stock_tracked,
                  serialised, xero_account_code, xero_item_code, archived_at, updated_at,
                  lower(name) AS "name_key!"
           FROM invoicing_products
           WHERE team_id = $1
             AND (lower(name), id) > (COALESCE($2::text, ''), COALESCE($3::uuid, '00000000-0000-0000-0000-000000000000'))
             AND ($4 OR archived_at IS NULL)
             AND ($5::text IS NULL OR name ILIKE $5 OR sku ILIKE $5)
           ORDER BY lower(name), id
           LIMIT $6"#,
        team_id,
        after_name,
        after_id,
        query.include_archived,
        pattern,
        limit + 1,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    tracing::Span::current().record("rows", i64::try_from(rows.len()).unwrap_or(i64::MAX));

    let has_more = rows.len() > usize::from(query.limit);
    let mut products = Vec::with_capacity(rows.len());
    let mut next = None;
    for row in rows.into_iter().take(usize::from(query.limit)) {
        next = Some(ProductCursor {
            name_key: row.name_key,
            id: row.id,
        });
        products.push(Product::try_from(ProductRow {
            id: row.id,
            team_id: row.team_id,
            kind: row.kind,
            sku: row.sku,
            name: row.name,
            unit: row.unit,
            default_price_minor: row.default_price_minor,
            cost_minor: row.cost_minor,
            tax_rate_id: row.tax_rate_id,
            default_interval_months: row.default_interval_months,
            default_bill_in_advance: row.default_bill_in_advance,
            stock_tracked: row.stock_tracked,
            serialised: row.serialised,
            xero_account_code: row.xero_account_code,
            xero_item_code: row.xero_item_code,
            archived_at: row.archived_at,
            updated_at: row.updated_at,
        })?);
    }
    Ok(ProductPage {
        products,
        next: next.filter(|_| has_more),
    })
}

#[tracing::instrument(name = "invoicing.db.product", skip_all, fields(team_id = %team_id, product_id = %id), err)]
pub(super) async fn product(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<Option<Product>, InvoicingError> {
    sqlx::query_as!(
        ProductRow,
        r#"SELECT id, team_id, kind, sku, name, unit, default_price_minor, cost_minor,
                  tax_rate_id, default_interval_months, default_bill_in_advance, stock_tracked,
                  serialised, xero_account_code, xero_item_code, archived_at, updated_at
           FROM invoicing_products
           WHERE id = $1 AND team_id = $2"#,
        id,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?
    .map(Product::try_from)
    .transpose()
}

#[tracing::instrument(name = "invoicing.db.insert_product", skip_all, fields(team_id = %product.team_id, product_id = %product.id), err)]
pub(super) async fn insert_product(
    pool: &PgPool,
    product: Product,
) -> Result<Product, InvoicingError> {
    let kind: &'static str = product.kind.into();
    sqlx::query_as!(
        ProductRow,
        r#"INSERT INTO invoicing_products (
               id, team_id, kind, sku, name, unit, default_price_minor, cost_minor, tax_rate_id,
               default_interval_months, default_bill_in_advance, stock_tracked, serialised,
               xero_account_code, xero_item_code, archived_at
           )
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
           RETURNING id, team_id, kind, sku, name, unit, default_price_minor, cost_minor,
                     tax_rate_id, default_interval_months, default_bill_in_advance,
                     stock_tracked, serialised, xero_account_code, xero_item_code, archived_at,
                     updated_at"#,
        product.id,
        product.team_id,
        kind,
        product.sku,
        product.name,
        product.unit,
        product.default_price_minor,
        product.cost_minor,
        product.tax_rate_id,
        product.default_interval_months.map(i16::from),
        product.default_bill_in_advance,
        product.stock_tracked,
        product.serialised,
        product.xero_account_code,
        product.xero_item_code,
        product.archived_at,
    )
    .fetch_one(pool)
    .await
    .map_err(product_write)?
    .try_into()
}

#[tracing::instrument(name = "invoicing.db.update_product", skip_all, fields(team_id = %team_id, product_id = %id), err)]
pub(super) async fn update_product(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
    apply: impl Apply<Product>,
) -> Result<Product, InvoicingError> {
    let mut tx = pool.begin().await.map_err(storage)?;
    let current: Product = sqlx::query_as!(
        ProductRow,
        r#"SELECT id, team_id, kind, sku, name, unit, default_price_minor, cost_minor,
                  tax_rate_id, default_interval_months, default_bill_in_advance, stock_tracked,
                  serialised, xero_account_code, xero_item_code, archived_at, updated_at
           FROM invoicing_products
           WHERE id = $1 AND team_id = $2
           FOR UPDATE"#,
        id,
        team_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?
    .ok_or(InvoicingError::NotFound("product"))?
    .try_into()?;
    let next = apply(current)?;
    let kind: &'static str = next.kind.into();
    let row = sqlx::query_as!(
        ProductRow,
        r#"UPDATE invoicing_products SET
               kind = $3, sku = $4, name = $5, unit = $6, default_price_minor = $7,
               cost_minor = $8, tax_rate_id = $9, default_interval_months = $10,
               default_bill_in_advance = $11, stock_tracked = $12, serialised = $13,
               xero_account_code = $14, xero_item_code = $15, archived_at = $16,
               updated_at = now()
           WHERE id = $1 AND team_id = $2
           RETURNING id, team_id, kind, sku, name, unit, default_price_minor, cost_minor,
                     tax_rate_id, default_interval_months, default_bill_in_advance,
                     stock_tracked, serialised, xero_account_code, xero_item_code, archived_at,
                     updated_at"#,
        id,
        team_id,
        kind,
        next.sku,
        next.name,
        next.unit,
        next.default_price_minor,
        next.cost_minor,
        next.tax_rate_id,
        next.default_interval_months.map(i16::from),
        next.default_bill_in_advance,
        next.stock_tracked,
        next.serialised,
        next.xero_account_code,
        next.xero_item_code,
        next.archived_at,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(product_write)?;
    tx.commit().await.map_err(storage)?;
    row.try_into()
}

/// Its customer prices go with it (`ON DELETE CASCADE`).
#[tracing::instrument(name = "invoicing.db.delete_product", skip_all, fields(team_id = %team_id, product_id = %id), err)]
pub(super) async fn delete_product(
    pool: &PgPool,
    team_id: Uuid,
    id: Uuid,
) -> Result<(), InvoicingError> {
    let deleted = sqlx::query!(
        "DELETE FROM invoicing_products WHERE id = $1 AND team_id = $2",
        id,
        team_id,
    )
    .execute(pool)
    .await
    .map_err(|error| match violation(&error) {
        // On an invoice line or a recurring service: history keeps it.
        Some(Violation::ForeignKey) => InvoicingError::Conflict(
            "this product is on invoices or recurring services; archive it instead".into(),
        ),
        _ => storage(error),
    })?;
    if deleted.rows_affected() == 0 {
        return Err(InvoicingError::NotFound("product"));
    }
    Ok(())
}

/// The team's products among `ids`, inside a transaction.
#[tracing::instrument(name = "invoicing.db.products_by_ids", skip_all, fields(team_id = %team_id, count = ids.len()), err)]
pub(super) async fn products_by_ids(
    conn: &mut PgConnection,
    team_id: Uuid,
    ids: &[Uuid],
) -> Result<Vec<Product>, InvoicingError> {
    sqlx::query_as!(
        ProductRow,
        r#"SELECT id, team_id, kind, sku, name, unit, default_price_minor, cost_minor,
                  tax_rate_id, default_interval_months, default_bill_in_advance, stock_tracked,
                  serialised, xero_account_code, xero_item_code, archived_at, updated_at
           FROM invoicing_products
           WHERE id = ANY($1) AND team_id = $2"#,
        ids,
        team_id,
    )
    .fetch_all(conn)
    .await
    .map_err(storage)?
    .into_iter()
    .map(Product::try_from)
    .collect()
}

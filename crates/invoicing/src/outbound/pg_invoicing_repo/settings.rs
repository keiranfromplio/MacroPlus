//! `team_invoicing_settings`: one row per team, created on its first save.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{Violation, corrupt, storage, violation};
use crate::domain::{
    models::{CurrencyCode, DueDay, InvoicingError, InvoicingSettings},
    ports::Apply,
};

struct SettingsRow {
    team_id: Uuid,
    enabled: bool,
    currency: Option<String>,
    time_zone: Option<String>,
    default_tax_rate_id: Option<Uuid>,
    number_prefix: String,
    next_number: i64,
    due_day: i16,
    sender_name: Option<String>,
    sender_email: Option<String>,
    reply_to: Option<String>,
    template_intro: Option<String>,
    template_footer: Option<String>,
    payment_details: Option<String>,
    xero_holder_user_id: Option<String>,
    xero_tenant_id: Option<String>,
    xero_sales_account_code: Option<String>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<SettingsRow> for InvoicingSettings {
    type Error = InvoicingError;

    fn try_from(row: SettingsRow) -> Result<Self, Self::Error> {
        let currency = row
            .currency
            .as_deref()
            .map(CurrencyCode::parse)
            .transpose()
            .map_err(|_| corrupt("currency"))?;
        let time_zone = row
            .time_zone
            .as_deref()
            .map(|zone| zone.parse::<Tz>())
            .transpose()
            .map_err(|_| corrupt("time zone"))?;
        let due_day = u8::try_from(row.due_day)
            .ok()
            .and_then(|day| DueDay::new(day).ok())
            .ok_or_else(|| corrupt("due day"))?;
        Ok(Self {
            team_id: row.team_id,
            enabled: row.enabled,
            currency,
            time_zone,
            default_tax_rate_id: row.default_tax_rate_id,
            number_prefix: row.number_prefix,
            next_number: row.next_number,
            due_day,
            sender_name: row.sender_name,
            sender_email: row.sender_email,
            reply_to: row.reply_to,
            template_intro: row.template_intro,
            template_footer: row.template_footer,
            payment_details: row.payment_details,
            xero_holder_user_id: row.xero_holder_user_id,
            xero_tenant_id: row.xero_tenant_id,
            xero_sales_account_code: row.xero_sales_account_code,
            updated_at: Some(row.updated_at),
        })
    }
}

#[tracing::instrument(name = "invoicing.db.settings", skip_all, fields(team_id = %team_id), err)]
pub(super) async fn settings(
    pool: &PgPool,
    team_id: Uuid,
) -> Result<Option<InvoicingSettings>, InvoicingError> {
    let mut conn = pool.acquire().await.map_err(storage)?;
    read(&mut conn, team_id, false).await
}

async fn read(
    conn: &mut PgConnection,
    team_id: Uuid,
    lock: bool,
) -> Result<Option<InvoicingSettings>, InvoicingError> {
    // Two statements rather than a conditional lock: each is a primary key read.
    let row = if lock {
        sqlx::query_as!(
            SettingsRow,
            r#"SELECT team_id, enabled, currency, time_zone, default_tax_rate_id, number_prefix,
                      next_number, due_day, sender_name, sender_email, reply_to, template_intro,
                      template_footer, payment_details, xero_holder_user_id, xero_tenant_id,
                      xero_sales_account_code, updated_at
               FROM team_invoicing_settings WHERE team_id = $1 FOR UPDATE"#,
            team_id,
        )
        .fetch_optional(&mut *conn)
        .await
    } else {
        sqlx::query_as!(
            SettingsRow,
            r#"SELECT team_id, enabled, currency, time_zone, default_tax_rate_id, number_prefix,
                      next_number, due_day, sender_name, sender_email, reply_to, template_intro,
                      template_footer, payment_details, xero_holder_user_id, xero_tenant_id,
                      xero_sales_account_code, updated_at
               FROM team_invoicing_settings WHERE team_id = $1"#,
            team_id,
        )
        .fetch_optional(&mut *conn)
        .await
    }
    .map_err(storage)?;
    row.map(InvoicingSettings::try_from).transpose()
}

/// Lock the team's row (creating it with the defaults first), apply the
/// change, and store every field.
#[tracing::instrument(name = "invoicing.db.update_settings", skip_all, fields(team_id = %team_id), err)]
pub(super) async fn update_settings(
    pool: &PgPool,
    team_id: Uuid,
    apply: impl Apply<InvoicingSettings>,
) -> Result<InvoicingSettings, InvoicingError> {
    let mut tx = pool.begin().await.map_err(storage)?;
    sqlx::query!(
        "INSERT INTO team_invoicing_settings (team_id) VALUES ($1) ON CONFLICT (team_id) DO NOTHING",
        team_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(storage)?;
    let current = read(&mut tx, team_id, true)
        .await?
        .ok_or_else(|| corrupt("settings row"))?;
    let next = apply(current)?;

    let row = sqlx::query_as!(
        SettingsRow,
        r#"UPDATE team_invoicing_settings SET
               enabled = $2, currency = $3, time_zone = $4, default_tax_rate_id = $5,
               number_prefix = $6, next_number = $7, due_day = $8, sender_name = $9,
               reply_to = $10, template_intro = $11, template_footer = $12,
               payment_details = $13, xero_holder_user_id = $14, xero_tenant_id = $15,
               xero_sales_account_code = $16, sender_email = $17, updated_at = now()
           WHERE team_id = $1
           RETURNING team_id, enabled, currency, time_zone, default_tax_rate_id, number_prefix,
                     next_number, due_day, sender_name, sender_email, reply_to, template_intro,
                     template_footer, payment_details, xero_holder_user_id, xero_tenant_id,
                     xero_sales_account_code, updated_at"#,
        team_id,
        next.enabled,
        next.currency.as_ref().map(CurrencyCode::as_str),
        next.time_zone.map(|zone| zone.name()),
        next.default_tax_rate_id,
        next.number_prefix,
        next.next_number,
        i16::from(next.due_day.get()),
        next.sender_name,
        next.reply_to,
        next.template_intro,
        next.template_footer,
        next.payment_details,
        next.xero_holder_user_id,
        next.xero_tenant_id,
        next.xero_sales_account_code,
        next.sender_email,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| match violation(&error) {
        // The default rate was deleted after the service checked it.
        Some(Violation::ForeignKey) => InvoicingError::NotFound("tax rate"),
        _ => storage(error),
    })?;
    tx.commit().await.map_err(storage)?;
    InvoicingSettings::try_from(row)
}

//! Members' invoicing access: `team_user.invoicing_access`, with admins and
//! owners always in. Read only: the column belongs to `team_user`, so
//! `crates/teams` writes it (`set_member_invoicing_access`), as it does
//! `crm_access`.

use sqlx::PgPool;
use uuid::Uuid;

use super::storage;
use crate::domain::models::{InvoicingError, MemberAccess};

/// Most members one team lists.
const MAX_MEMBERS: i64 = 5000;

#[tracing::instrument(name = "invoicing.db.member_has_access", skip_all, fields(team_id = %team_id), err)]
pub(super) async fn member_has_access(
    pool: &PgPool,
    team_id: Uuid,
    user_id: &str,
) -> Result<bool, InvoicingError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM team_user
               WHERE team_id = $1 AND user_id = $2
                 AND (invoicing_access OR team_role <> 'member')
           ) AS "allowed!""#,
        team_id,
        user_id,
    )
    .fetch_one(pool)
    .await
    .map_err(storage)
}

#[tracing::instrument(name = "invoicing.db.member_access", skip_all, fields(team_id = %team_id), err)]
pub(super) async fn member_access(
    pool: &PgPool,
    team_id: Uuid,
) -> Result<Vec<MemberAccess>, InvoicingError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, team_role <> 'member' AS "is_admin!", invoicing_access
           FROM team_user
           WHERE team_id = $1
           ORDER BY user_id
           LIMIT $2"#,
        team_id,
        MAX_MEMBERS,
    )
    .fetch_all(pool)
    .await
    .map_err(storage)?;
    Ok(rows
        .into_iter()
        .map(|row| MemberAccess {
            user_id: row.user_id,
            is_admin: row.is_admin,
            invoicing_access: row.invoicing_access,
        })
        .collect())
}

#[tracing::instrument(name = "invoicing.db.member", skip_all, fields(team_id = %team_id), err)]
pub(super) async fn member(
    pool: &PgPool,
    team_id: Uuid,
    user_id: &str,
) -> Result<Option<MemberAccess>, InvoicingError> {
    let row = sqlx::query!(
        r#"SELECT user_id, team_role <> 'member' AS "is_admin!", invoicing_access
           FROM team_user
           WHERE team_id = $1 AND user_id = $2"#,
        team_id,
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(storage)?;
    Ok(row.map(|row| MemberAccess {
        user_id: row.user_id,
        is_admin: row.is_admin,
        invoicing_access: row.invoicing_access,
    }))
}

//! Invoicing's member switch, written by the teams domain that owns
//! `team_user`, as it writes `crm_access`.

use entity_access::domain::models::AccessError;
use invoicing::domain::{models::InvoicingError, ports::MemberAccessWriter};
use macro_user_id::user_id::MacroUserIdStr;
use teams::domain::{model::TeamError, team_repo::TeamRepository};
use uuid::Uuid;

/// [`MemberAccessWriter`] over the teams repository.
pub struct TeamsInvoicingAccess<R>(pub R);

#[async_trait::async_trait]
impl<R: TeamRepository + Send + Sync> MemberAccessWriter for TeamsInvoicingAccess<R> {
    async fn set_invoicing_access(
        &self,
        team_id: Uuid,
        actor: &MacroUserIdStr<'_>,
        member: &str,
        enabled: bool,
    ) -> Result<(), InvoicingError> {
        let member = MacroUserIdStr::parse_from_str(member)
            .map_err(|_| InvoicingError::NotFound("team member"))?;
        self.0
            .set_member_invoicing_access(team_id, actor, &member, enabled)
            .await
            .map_err(invoicing_error)
    }
}

fn invoicing_error(error: TeamError) -> InvoicingError {
    match error {
        TeamError::AccessError(AccessError::Unauthorized) => InvoicingError::AdminRequired,
        TeamError::TeamMemberNotFound(_) => InvoicingError::NotFound("team member"),
        TeamError::BadRequest(message) => InvoicingError::Invalid(message),
        TeamError::Busy => InvoicingError::Conflict(TeamError::Busy.to_string()),
        error => InvoicingError::internal(error),
    }
}

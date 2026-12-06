//! Capability tokens for invoicing calls, minted the way CRM mints its own.
//!
//! Every service method takes an [`InvoicingTeamReceipt`]: proof, from
//! `entity_access`, of the caller's current team and role. A call that
//! addresses a CRM company also takes a [`CompanyReceipt`]: the caller can
//! see the company (after merges, the company that stays) and the team that
//! owns it. The service then checks rollout, the member's invoicing access
//! and, for admin-only changes, the role. Receipt constructors are
//! crate-private, so only an access check produces one.

use std::sync::Arc;

use entity_access::domain::{
    models::{
        AccessError, Entity, EntityAccessAuth, EntityAccessReceipt, EntityPermission, EntityType,
        MemberTeamRole, TeamRole, ViewAccessLevel,
    },
    ports::EntityAccessService,
};
use macro_user_id::user_id::MacroUserIdStr;
use uuid::Uuid;

use crate::domain::models::InvoicingError;

#[cfg(test)]
mod test;

/// Capability for a call scoped to the caller's team.
#[derive(Debug)]
pub struct InvoicingTeamReceipt {
    receipt: EntityAccessReceipt<MemberTeamRole>,
    team_id: Uuid,
}

impl InvoicingTeamReceipt {
    fn new(receipt: EntityAccessReceipt<MemberTeamRole>, team_id: Uuid) -> Self {
        Self { receipt, team_id }
    }

    /// The team whose invoicing the call addresses.
    pub fn team_id(&self) -> Uuid {
        self.team_id
    }

    /// Whether the caller is a team admin or owner.
    pub(crate) fn is_admin(&self) -> bool {
        self.receipt
            .entity_permission()
            .allows_team_role(TeamRole::Admin)
    }

    /// The person the call acts for. Only people use invoicing: bots,
    /// internal calls and anonymous callers have none.
    pub(crate) fn member(&self) -> Option<&MacroUserIdStr<'static>> {
        match self.receipt.auth() {
            EntityAccessAuth::Authenticated(user) => Some(user),
            EntityAccessAuth::Bot(_)
            | EntityAccessAuth::Internal
            | EntityAccessAuth::Unauthenticated => None,
        }
    }

    /// Test-only: a receipt for `user` with `role` in `team_id`, unchecked.
    #[cfg(test)]
    pub(crate) fn dangerously_for(team_id: Uuid, user: &str, role: TeamRole) -> Self {
        use macro_user_id::cowlike::CowLike;
        let user = MacroUserIdStr::parse_from_str(user)
            .expect("test user id")
            .into_owned();
        let receipt = EntityAccessReceipt::try_new_authenticated_user(
            user,
            Entity {
                entity_id: team_id.to_string(),
                entity_type: EntityType::Team,
            },
            EntityPermission::TeamRole { role },
        )
        .expect("a team role satisfies MemberTeamRole");
        Self::new(receipt, team_id)
    }
}

/// Capability for a call addressing one CRM company the caller can see.
#[derive(Debug)]
pub struct CompanyReceipt {
    receipt: EntityAccessReceipt<ViewAccessLevel>,
    company_id: Uuid,
    team_id: Uuid,
}

impl CompanyReceipt {
    /// The company, after merges: the one that stays.
    pub fn company_id(&self) -> Uuid {
        self.company_id
    }

    /// The team that owns the company.
    pub fn team_id(&self) -> Uuid {
        self.team_id
    }

    /// The underlying verified receipt.
    pub fn receipt(&self) -> &EntityAccessReceipt<ViewAccessLevel> {
        &self.receipt
    }

    /// Test-only: a receipt for `company_id` in `team_id`, unchecked.
    #[cfg(test)]
    pub(crate) fn dangerously_for(company_id: Uuid, team_id: Uuid) -> Self {
        Self {
            receipt: EntityAccessReceipt::dangerously_assert_internal_user(
                &company_id.to_string(),
                EntityType::CrmCompany,
            ),
            company_id,
            team_id,
        }
    }
}

/// Mints invoicing receipts for an authenticated person. Object safe
/// (`async_trait`) so the GraphQL context can hold it as `Arc<dyn _>`.
#[async_trait::async_trait]
pub trait InvoicingAuthorizer: Send + Sync {
    /// The caller's current team and role.
    async fn team(
        &self,
        user: MacroUserIdStr<'static>,
    ) -> Result<InvoicingTeamReceipt, InvoicingError>;

    /// The caller's view of a CRM company, following merges.
    async fn company(
        &self,
        user: MacroUserIdStr<'static>,
        company_id: Uuid,
    ) -> Result<CompanyReceipt, InvoicingError>;
}

/// [`InvoicingAuthorizer`] over the entity access service.
pub struct EntityAccessAuthorizer<A>(pub Arc<A>);

#[async_trait::async_trait]
impl<A: EntityAccessService> InvoicingAuthorizer for EntityAccessAuthorizer<A> {
    #[tracing::instrument(name = "invoicing.authorize_team", skip_all, err)]
    async fn team(
        &self,
        user: MacroUserIdStr<'static>,
    ) -> Result<InvoicingTeamReceipt, InvoicingError> {
        let team = self
            .0
            .get_user_team(&user)
            .await
            .map_err(access_error)?
            .ok_or(InvoicingError::AccessDenied)?;
        let receipt = EntityAccessReceipt::try_new_authenticated_user(
            user,
            Entity {
                entity_id: team.team_id.to_string(),
                entity_type: EntityType::Team,
            },
            EntityPermission::TeamRole { role: team.role },
        )
        .map_err(access_error)?;
        Ok(InvoicingTeamReceipt::new(receipt, team.team_id))
    }

    /// As `CrmCompanyReceipt::for_user`: resolve a merged company's id to the
    /// one that stays, then read the caller's permission and its team.
    #[tracing::instrument(
        name = "invoicing.authorize_company",
        skip_all,
        fields(company_id = %company_id),
        err
    )]
    async fn company(
        &self,
        user: MacroUserIdStr<'static>,
        company_id: Uuid,
    ) -> Result<CompanyReceipt, InvoicingError> {
        let current = self
            .0
            .current_entity_id(&company_id.to_string(), EntityType::CrmCompany)
            .await
            .map_err(access_error)?;
        let current_id =
            Uuid::parse_str(&current).map_err(|_| InvoicingError::NotFound("company"))?;
        let (permission, team_id, _role) = self
            .0
            .get_crm_entity_permission_with_team(Some(&user), &current, EntityType::CrmCompany)
            .await
            .map_err(access_error)?;
        let receipt = EntityAccessReceipt::try_new_authenticated_user(
            user,
            Entity {
                entity_id: current,
                entity_type: EntityType::CrmCompany,
            },
            permission,
        )
        .map_err(access_error)?;
        Ok(CompanyReceipt {
            receipt,
            company_id: current_id,
            team_id,
        })
    }
}

/// An access check's failure as the caller sees it.
fn access_error(error: AccessError) -> InvoicingError {
    match error {
        AccessError::Unauthorized | AccessError::UnauthorizedWithMessage(_) => {
            InvoicingError::AccessDenied
        }
        AccessError::NotFound(_) => InvoicingError::NotFound("company"),
        AccessError::BadRequest(message) => InvoicingError::Invalid(message.to_owned()),
        error @ (AccessError::Unavailable(_) | AccessError::Internal(_)) => {
            InvoicingError::internal(error)
        }
    }
}

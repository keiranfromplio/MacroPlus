//! Request capabilities supplied by the application composition root.

use std::sync::Arc;

use async_graphql::Context;
use graphql_common::require_authenticated_user;
use invoicing::domain::{
    auth::{CompanyReceipt, InvoicingAuthorizer, InvoicingTeamReceipt},
    models::InvoicingError,
    service::InvoicingService,
};
use uuid::Uuid;

use crate::graphql_error;

/// The invoicing service and the authorizer that mints its receipts.
#[derive(Clone)]
pub struct InvoicingGraphqlContext {
    service: Arc<dyn InvoicingService>,
    authorizer: Arc<dyn InvoicingAuthorizer>,
}

impl InvoicingGraphqlContext {
    /// A context over the composition root's service and authorizer.
    pub fn new(
        service: Arc<dyn InvoicingService>,
        authorizer: Arc<dyn InvoicingAuthorizer>,
    ) -> Self {
        Self {
            service,
            authorizer,
        }
    }

    pub(crate) fn service(&self) -> &dyn InvoicingService {
        self.service.as_ref()
    }
}

/// The signed-in caller's team receipt, or why there is none.
pub(crate) async fn team_receipt(
    ctx: &Context<'_>,
) -> async_graphql::Result<Result<InvoicingTeamReceipt, InvoicingError>> {
    let user = require_authenticated_user(ctx)?;
    let services = ctx.data::<InvoicingGraphqlContext>()?;
    Ok(services.authorizer.team(user).await)
}

/// The request's invoicing context and the signed-in caller's team receipt.
pub(crate) async fn team<'a>(
    ctx: &Context<'a>,
) -> async_graphql::Result<(&'a InvoicingGraphqlContext, InvoicingTeamReceipt)> {
    let receipt = team_receipt(ctx).await?.map_err(graphql_error)?;
    Ok((ctx.data::<InvoicingGraphqlContext>()?, receipt))
}

/// The signed-in caller's view of a CRM company.
pub(crate) async fn company(
    ctx: &Context<'_>,
    services: &InvoicingGraphqlContext,
    company_id: Uuid,
) -> async_graphql::Result<CompanyReceipt> {
    let user = require_authenticated_user(ctx)?;
    services
        .authorizer
        .company(user, company_id)
        .await
        .map_err(graphql_error)
}

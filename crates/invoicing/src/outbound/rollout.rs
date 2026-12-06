//! Where the invoicing rollout is decided.

#[cfg(test)]
mod test;

use feature_flags::FeatureFlags;
use macro_user_id::user_id::MacroUserIdStr;

use crate::domain::ports::InvoicingRollout;

/// Per-user rollout key, shared with the web registry. A missing flag is off.
pub const INVOICING_FLAG: &str = "enable-invoicing";

/// The rollout read from the caller's feature flags; failing to load them is off.
pub struct FlaggedInvoicing<F>(pub F);

#[async_trait::async_trait]
impl<F: FeatureFlags> InvoicingRollout for FlaggedInvoicing<F> {
    #[tracing::instrument(name = "invoicing.rollout", skip_all)]
    async fn enabled_for(&self, user_id: &MacroUserIdStr<'_>) -> bool {
        match self.0.load(user_id).await {
            Ok(flags) => flags.is_enabled(INVOICING_FLAG),
            Err(error) => {
                tracing::warn!(error = ?error, "failed to load the invoicing flag; invoicing stays off");
                false
            }
        }
    }
}

/// A local stack has invoicing on for everyone; the composition root chooses
/// it only for the local environment.
pub struct LocalInvoicing;

#[async_trait::async_trait]
impl InvoicingRollout for LocalInvoicing {
    async fn enabled_for(&self, _user_id: &MacroUserIdStr<'_>) -> bool {
        true
    }
}

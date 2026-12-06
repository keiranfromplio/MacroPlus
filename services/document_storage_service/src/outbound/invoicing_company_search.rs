//! Invoicing's customer search by company name, over CRM's company search:
//! CRM owns `crm_companies` and decides who may read its names.

use crm::domain::{model::CrmError, search_repo::CrmSearchRepository};
use invoicing::domain::{models::InvoicingError, ports::CompanyNameSearch};
use uuid::Uuid;

/// [`CompanyNameSearch`] over CRM's search repository.
pub struct CrmCompanyNameSearch<R>(pub R);

#[async_trait::async_trait]
impl<R: CrmSearchRepository> CompanyNameSearch for CrmCompanyNameSearch<R> {
    async fn companies_matching(
        &self,
        team_id: Uuid,
        user_id: &str,
        term: &str,
        among: &[Uuid],
    ) -> Result<Vec<Uuid>, InvoicingError> {
        if !self
            .0
            .member_has_crm_access(team_id, user_id)
            .await
            .map_err(invoicing_error)?
        {
            return Err(InvoicingError::AccessDenied);
        }
        // Every company in `among` can match, so the limit never cuts one
        // off. Hidden companies stay out, as in CRM's own search.
        let limit = i64::try_from(among.len()).unwrap_or(i64::MAX);
        let matches = self
            .0
            .search_company_names(&team_id, term, &[], among, None, false, limit, None)
            .await
            .map_err(invoicing_error)?;
        Ok(matches.into_iter().map(|company| company.id).collect())
    }
}

fn invoicing_error(error: CrmError) -> InvoicingError {
    match error {
        CrmError::AccessDenied => InvoicingError::AccessDenied,
        error => InvoicingError::internal(error),
    }
}

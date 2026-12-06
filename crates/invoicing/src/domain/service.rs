//! The invoicing use cases and the policy every one of them applies.
//!
//! Each call is admitted in the same order: the caller must be a person
//! (not a bot or program), `enable-invoicing` must be on for them (fail
//! closed), and they must have invoicing access (their member switch, or
//! the admin or owner role, which always has it). Settings, tax rates,
//! member access changes and deleting a billing profile also need the admin
//! or owner role. A call that
//! names a CRM company must name one in the caller's team.

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::{
    auth::{CompanyReceipt, InvoicingTeamReceipt},
    invoice_ports::InvoiceRepository,
    invoices::InvoiceService,
    models::{
        Customer, CustomerPage, CustomerPatch, CustomerPrice, CustomerQuery, CustomerSite,
        InvoicingError, InvoicingSettings, MAX_CUSTOMER_PRICES, MAX_SEARCHED_CUSTOMERS, MAX_SITES,
        MAX_TAX_RATES, MemberAccess, NewCustomer, NewCustomerSite, NewProduct, NewTaxRate, Product,
        ProductPage, ProductPatch, ProductQuery, SettingsPatch, SitePatch, TaxRate, TaxRatePatch,
        record_team,
    },
    ports::{CompanyNameSearch, InvoicingRepository, InvoicingRollout, MemberAccessWriter},
    pricing::{PriceLevels, ResolvedPrice, resolve_unit_price},
};

#[cfg(test)]
mod test;

/// What the caller may do in invoicing, for showing or hiding the section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewerAccess {
    /// `enable-invoicing` is on for the caller.
    pub available: bool,
    /// The caller may use invoicing.
    pub has_access: bool,
    /// The caller may change settings, tax rates and member access.
    pub is_admin: bool,
}

/// The invoicing use cases, with the invoice ones of [`InvoiceService`].
/// Object safe (`async_trait`) so the GraphQL adapter holds it as
/// `Arc<dyn InvoicingService>`.
#[async_trait::async_trait]
pub trait InvoicingService: InvoiceService {
    /// What the caller may do; never fails on rollout or access.
    async fn viewer_access(
        &self,
        team: &InvoicingTeamReceipt,
    ) -> Result<ViewerAccess, InvoicingError>;

    /// The team's settings, or the defaults.
    async fn settings(
        &self,
        team: &InvoicingTeamReceipt,
    ) -> Result<InvoicingSettings, InvoicingError>;

    /// Change the team's settings. Admin.
    async fn update_settings(
        &self,
        team: &InvoicingTeamReceipt,
        patch: SettingsPatch,
    ) -> Result<InvoicingSettings, InvoicingError>;

    /// Every member's invoicing access. Admin.
    async fn member_access(
        &self,
        team: &InvoicingTeamReceipt,
    ) -> Result<Vec<MemberAccess>, InvoicingError>;

    /// Turn a member's invoicing access on or off. Admin.
    async fn set_member_access(
        &self,
        team: &InvoicingTeamReceipt,
        user_id: &str,
        enabled: bool,
    ) -> Result<MemberAccess, InvoicingError>;

    /// The team's tax rates by name.
    async fn tax_rates(&self, team: &InvoicingTeamReceipt) -> Result<Vec<TaxRate>, InvoicingError>;

    /// Add a tax rate. Admin.
    async fn create_tax_rate(
        &self,
        team: &InvoicingTeamReceipt,
        rate: NewTaxRate,
    ) -> Result<TaxRate, InvoicingError>;

    /// Change a tax rate. Admin.
    async fn update_tax_rate(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: TaxRatePatch,
    ) -> Result<TaxRate, InvoicingError>;

    /// Delete a tax rate no product or setting uses. Admin.
    async fn delete_tax_rate(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError>;

    /// A page of the catalogue by name.
    async fn products(
        &self,
        team: &InvoicingTeamReceipt,
        query: ProductQuery,
    ) -> Result<ProductPage, InvoicingError>;

    /// One product.
    async fn product(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<Product, InvoicingError>;

    /// Add a product.
    async fn create_product(
        &self,
        team: &InvoicingTeamReceipt,
        product: NewProduct,
    ) -> Result<Product, InvoicingError>;

    /// Change a product.
    async fn update_product(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: ProductPatch,
    ) -> Result<Product, InvoicingError>;

    /// Archive or restore a product.
    async fn set_product_archived(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        archived: bool,
    ) -> Result<Product, InvoicingError>;

    /// Delete a product and its customer prices.
    async fn delete_product(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError>;

    /// A page of the team's customers, newest first.
    async fn customers(
        &self,
        team: &InvoicingTeamReceipt,
        query: CustomerQuery,
    ) -> Result<CustomerPage, InvoicingError>;

    /// One customer.
    async fn customer(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<Customer, InvoicingError>;

    /// A CRM company's billing profile, if it has one.
    async fn company_customer(
        &self,
        team: &InvoicingTeamReceipt,
        company: &CompanyReceipt,
    ) -> Result<Option<Customer>, InvoicingError>;

    /// Set up billing for a CRM company that has none.
    async fn create_customer(
        &self,
        team: &InvoicingTeamReceipt,
        company: &CompanyReceipt,
        customer: NewCustomer,
    ) -> Result<Customer, InvoicingError>;

    /// Change a billing profile.
    async fn update_customer(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: CustomerPatch,
    ) -> Result<Customer, InvoicingError>;

    /// Delete a billing profile with its sites and own prices, so the CRM
    /// company is free to merge with one that has a profile. Admin.
    async fn delete_customer(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError>;

    /// A customer's sites by name.
    async fn sites(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
    ) -> Result<Vec<CustomerSite>, InvoicingError>;

    /// Add a site to a customer.
    async fn create_site(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        site: NewCustomerSite,
    ) -> Result<CustomerSite, InvoicingError>;

    /// Change a site.
    async fn update_site(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: SitePatch,
    ) -> Result<CustomerSite, InvoicingError>;

    /// Delete a site.
    async fn delete_site(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError>;

    /// A customer's own prices.
    async fn customer_prices(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
    ) -> Result<Vec<CustomerPrice>, InvoicingError>;

    /// Set a customer's own price for a product.
    async fn set_customer_price(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        product_id: Uuid,
        price_minor: i64,
    ) -> Result<CustomerPrice, InvoicingError>;

    /// Remove a customer's own price for a product; false when it had none.
    async fn remove_customer_price(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> Result<bool, InvoicingError>;

    /// The unit price a line for `product_id` would use, for `customer_id`
    /// when given, with `line_price` typed on the line when given.
    async fn resolve_price(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Option<Uuid>,
        product_id: Uuid,
        line_price: Option<i64>,
    ) -> Result<ResolvedPrice, InvoicingError>;
}

/// [`InvoicingService`] over a repository, the rollout gate and the teams
/// domain's writer of the member switch.
pub struct InvoicingServiceImpl<R> {
    pub(crate) repo: R,
    rollout: Arc<dyn InvoicingRollout>,
    access_writer: Arc<dyn MemberAccessWriter>,
    company_search: Arc<dyn CompanyNameSearch>,
}

impl<R: InvoicingRepository> InvoicingServiceImpl<R> {
    /// Compose the service.
    pub fn new(
        repo: R,
        rollout: Arc<dyn InvoicingRollout>,
        access_writer: Arc<dyn MemberAccessWriter>,
        company_search: Arc<dyn CompanyNameSearch>,
    ) -> Self {
        Self {
            repo,
            rollout,
            access_writer,
            company_search,
        }
    }

    /// Admit a person with invoicing access to whom invoicing is rolled out.
    pub(crate) async fn admit(&self, team: &InvoicingTeamReceipt) -> Result<(), InvoicingError> {
        record_team(team.team_id());
        let user = team.member().ok_or(InvoicingError::AccessDenied)?;
        if !self.rollout.enabled_for(user).await {
            return Err(InvoicingError::Unavailable);
        }
        if team.is_admin() {
            return Ok(());
        }
        if self
            .repo
            .member_has_access(team.team_id(), user.as_ref())
            .await?
        {
            Ok(())
        } else {
            Err(InvoicingError::AccessDenied)
        }
    }

    /// [`Self::admit`], then require the admin or owner role.
    async fn admit_admin(&self, team: &InvoicingTeamReceipt) -> Result<(), InvoicingError> {
        self.admit(team).await?;
        if team.is_admin() {
            Ok(())
        } else {
            Err(InvoicingError::AdminRequired)
        }
    }

    /// A tax rate the team owns, or not found.
    async fn require_tax_rate(&self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        self.repo
            .tax_rate(team_id, id)
            .await?
            .map(|_| ())
            .ok_or(InvoicingError::NotFound("tax rate"))
    }

    pub(crate) async fn require_customer(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> Result<Customer, InvoicingError> {
        self.repo
            .customer(team_id, id)
            .await?
            .ok_or(InvoicingError::NotFound("customer"))
    }

    pub(crate) async fn require_product(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> Result<Product, InvoicingError> {
        self.repo
            .product(team_id, id)
            .await?
            .ok_or(InvoicingError::NotFound("product"))
    }
}

/// A company of another team reads as missing, as any other team's row does.
fn same_team(team: &InvoicingTeamReceipt, company: &CompanyReceipt) -> Result<(), InvoicingError> {
    if company.team_id() == team.team_id() {
        Ok(())
    } else {
        Err(InvoicingError::NotFound("company"))
    }
}

fn record_count(count: usize) {
    tracing::Span::current().record("count", i64::try_from(count).unwrap_or(i64::MAX));
}

#[async_trait::async_trait]
impl<R: InvoicingRepository + InvoiceRepository> InvoicingService for InvoicingServiceImpl<R> {
    #[tracing::instrument(name = "invoicing.viewer_access", skip_all, fields(team_id = tracing::field::Empty), err)]
    async fn viewer_access(
        &self,
        team: &InvoicingTeamReceipt,
    ) -> Result<ViewerAccess, InvoicingError> {
        record_team(team.team_id());
        let Some(user) = team.member() else {
            return Ok(ViewerAccess {
                available: false,
                has_access: false,
                is_admin: false,
            });
        };
        let available = self.rollout.enabled_for(user).await;
        let is_admin = team.is_admin();
        let has_access = available
            && (is_admin
                || self
                    .repo
                    .member_has_access(team.team_id(), user.as_ref())
                    .await?);
        Ok(ViewerAccess {
            available,
            has_access,
            is_admin: has_access && is_admin,
        })
    }

    #[tracing::instrument(name = "invoicing.settings", skip_all, fields(team_id = tracing::field::Empty), err)]
    async fn settings(
        &self,
        team: &InvoicingTeamReceipt,
    ) -> Result<InvoicingSettings, InvoicingError> {
        self.admit(team).await?;
        let saved = self.repo.settings(team.team_id()).await?;
        Ok(saved.unwrap_or_else(|| InvoicingSettings::defaults(team.team_id())))
    }

    #[tracing::instrument(name = "invoicing.update_settings", skip_all, fields(team_id = tracing::field::Empty), err)]
    async fn update_settings(
        &self,
        team: &InvoicingTeamReceipt,
        patch: SettingsPatch,
    ) -> Result<InvoicingSettings, InvoicingError> {
        self.admit_admin(team).await?;
        if let Some(Some(rate_id)) = patch.default_tax_rate_id {
            self.require_tax_rate(team.team_id(), rate_id).await?;
        }
        self.repo
            .update_settings(team.team_id(), move |settings: InvoicingSettings| {
                settings.apply(patch)
            })
            .await
    }

    #[tracing::instrument(name = "invoicing.member_access", skip_all, fields(team_id = tracing::field::Empty, count = tracing::field::Empty), err)]
    async fn member_access(
        &self,
        team: &InvoicingTeamReceipt,
    ) -> Result<Vec<MemberAccess>, InvoicingError> {
        self.admit_admin(team).await?;
        let members = self.repo.member_access(team.team_id()).await?;
        record_count(members.len());
        Ok(members)
    }

    #[tracing::instrument(name = "invoicing.set_member_access", skip_all, fields(team_id = tracing::field::Empty, enabled = enabled), err)]
    async fn set_member_access(
        &self,
        team: &InvoicingTeamReceipt,
        user_id: &str,
        enabled: bool,
    ) -> Result<MemberAccess, InvoicingError> {
        self.admit_admin(team).await?;
        let actor = team.member().ok_or(InvoicingError::AccessDenied)?;
        self.access_writer
            .set_invoicing_access(team.team_id(), actor, user_id, enabled)
            .await?;
        // Read from the primary right after the write, so the reply shows it.
        self.repo
            .member(team.team_id(), user_id)
            .await?
            .ok_or(InvoicingError::NotFound("team member"))
    }

    #[tracing::instrument(name = "invoicing.tax_rates", skip_all, fields(team_id = tracing::field::Empty, count = tracing::field::Empty), err)]
    async fn tax_rates(&self, team: &InvoicingTeamReceipt) -> Result<Vec<TaxRate>, InvoicingError> {
        self.admit(team).await?;
        let limit = i64::try_from(MAX_TAX_RATES).unwrap_or(i64::MAX);
        let rates = self.repo.tax_rates(team.team_id(), limit).await?;
        record_count(rates.len());
        Ok(rates)
    }

    #[tracing::instrument(name = "invoicing.create_tax_rate", skip_all, fields(team_id = tracing::field::Empty, tax_rate_id = tracing::field::Empty), err)]
    async fn create_tax_rate(
        &self,
        team: &InvoicingTeamReceipt,
        rate: NewTaxRate,
    ) -> Result<TaxRate, InvoicingError> {
        self.admit_admin(team).await?;
        let rate = rate.into_tax_rate(team.team_id(), Utc::now())?;
        tracing::Span::current().record("tax_rate_id", tracing::field::display(rate.id));
        let limit = i64::try_from(MAX_TAX_RATES).unwrap_or(i64::MAX);
        let existing = self.repo.tax_rates(team.team_id(), limit).await?;
        if existing.len() >= MAX_TAX_RATES {
            return Err(InvoicingError::Invalid(format!(
                "a team keeps at most {MAX_TAX_RATES} tax rates"
            )));
        }
        self.repo.insert_tax_rate(rate).await
    }

    #[tracing::instrument(name = "invoicing.update_tax_rate", skip_all, fields(team_id = tracing::field::Empty, tax_rate_id = %id), err)]
    async fn update_tax_rate(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: TaxRatePatch,
    ) -> Result<TaxRate, InvoicingError> {
        self.admit_admin(team).await?;
        self.repo
            .update_tax_rate(team.team_id(), id, move |rate: TaxRate| rate.apply(patch))
            .await
    }

    #[tracing::instrument(name = "invoicing.delete_tax_rate", skip_all, fields(team_id = tracing::field::Empty, tax_rate_id = %id), err)]
    async fn delete_tax_rate(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError> {
        self.admit_admin(team).await?;
        self.repo.delete_tax_rate(team.team_id(), id).await
    }

    #[tracing::instrument(name = "invoicing.products", skip_all, fields(team_id = tracing::field::Empty, count = tracing::field::Empty, searched = query.search.is_some()), err)]
    async fn products(
        &self,
        team: &InvoicingTeamReceipt,
        query: ProductQuery,
    ) -> Result<ProductPage, InvoicingError> {
        self.admit(team).await?;
        let query = query.validated()?;
        let page = self.repo.products(team.team_id(), &query).await?;
        record_count(page.products.len());
        Ok(page)
    }

    #[tracing::instrument(name = "invoicing.product", skip_all, fields(team_id = tracing::field::Empty, product_id = %id), err)]
    async fn product(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<Product, InvoicingError> {
        self.admit(team).await?;
        self.require_product(team.team_id(), id).await
    }

    #[tracing::instrument(name = "invoicing.create_product", skip_all, fields(team_id = tracing::field::Empty, product_id = tracing::field::Empty), err)]
    async fn create_product(
        &self,
        team: &InvoicingTeamReceipt,
        product: NewProduct,
    ) -> Result<Product, InvoicingError> {
        self.admit(team).await?;
        let product = product.into_product(team.team_id(), Utc::now())?;
        tracing::Span::current().record("product_id", tracing::field::display(product.id));
        if let Some(rate_id) = product.tax_rate_id {
            self.require_tax_rate(team.team_id(), rate_id).await?;
        }
        self.repo.insert_product(product).await
    }

    #[tracing::instrument(name = "invoicing.update_product", skip_all, fields(team_id = tracing::field::Empty, product_id = %id), err)]
    async fn update_product(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: ProductPatch,
    ) -> Result<Product, InvoicingError> {
        self.admit(team).await?;
        if let Some(Some(rate_id)) = patch.tax_rate_id {
            self.require_tax_rate(team.team_id(), rate_id).await?;
        }
        self.repo
            .update_product(team.team_id(), id, move |product: Product| {
                product.apply(patch)
            })
            .await
    }

    #[tracing::instrument(name = "invoicing.set_product_archived", skip_all, fields(team_id = tracing::field::Empty, product_id = %id, archived = archived), err)]
    async fn set_product_archived(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        archived: bool,
    ) -> Result<Product, InvoicingError> {
        self.admit(team).await?;
        let now = Utc::now();
        self.repo
            .update_product(team.team_id(), id, move |mut product: Product| {
                // Archiving twice keeps the first time.
                product.archived_at = match (archived, product.archived_at) {
                    (true, Some(at)) => Some(at),
                    (true, None) => Some(now),
                    (false, _) => None,
                };
                Ok(product)
            })
            .await
    }

    #[tracing::instrument(name = "invoicing.delete_product", skip_all, fields(team_id = tracing::field::Empty, product_id = %id), err)]
    async fn delete_product(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError> {
        self.admit(team).await?;
        self.repo.delete_product(team.team_id(), id).await
    }

    #[tracing::instrument(name = "invoicing.customers", skip_all, fields(team_id = tracing::field::Empty, count = tracing::field::Empty), err)]
    async fn customers(
        &self,
        team: &InvoicingTeamReceipt,
        query: CustomerQuery,
    ) -> Result<CustomerPage, InvoicingError> {
        self.admit(team).await?;
        let mut query = query.validated()?;
        let term = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|term| !term.is_empty());
        // CRM owns the names: it narrows the team's customers' companies to
        // those matching, and the page is read among them.
        if let Some(term) = term {
            let user = team.member().ok_or(InvoicingError::AccessDenied)?;
            let among = self
                .repo
                .customer_company_ids(team.team_id(), query.status, MAX_SEARCHED_CUSTOMERS)
                .await?;
            let matching = if among.is_empty() {
                among
            } else {
                self.company_search
                    .companies_matching(team.team_id(), user.as_ref(), term, &among)
                    .await?
            };
            query.company_ids = Some(matching);
        }
        let page = self.repo.customers(team.team_id(), &query).await?;
        record_count(page.customers.len());
        Ok(page)
    }

    #[tracing::instrument(name = "invoicing.customer", skip_all, fields(team_id = tracing::field::Empty, customer_id = %id), err)]
    async fn customer(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<Customer, InvoicingError> {
        self.admit(team).await?;
        self.require_customer(team.team_id(), id).await
    }

    #[tracing::instrument(name = "invoicing.company_customer", skip_all, fields(team_id = tracing::field::Empty, company_id = %company.company_id()), err)]
    async fn company_customer(
        &self,
        team: &InvoicingTeamReceipt,
        company: &CompanyReceipt,
    ) -> Result<Option<Customer>, InvoicingError> {
        self.admit(team).await?;
        same_team(team, company)?;
        self.repo
            .customer_for_company(team.team_id(), company.company_id())
            .await
    }

    #[tracing::instrument(name = "invoicing.create_customer", skip_all, fields(team_id = tracing::field::Empty, company_id = %company.company_id(), customer_id = tracing::field::Empty), err)]
    async fn create_customer(
        &self,
        team: &InvoicingTeamReceipt,
        company: &CompanyReceipt,
        customer: NewCustomer,
    ) -> Result<Customer, InvoicingError> {
        self.admit(team).await?;
        same_team(team, company)?;
        let customer = customer.into_customer(team.team_id(), company.company_id(), Utc::now())?;
        tracing::Span::current().record("customer_id", tracing::field::display(customer.id));
        self.repo.insert_customer(customer).await
    }

    #[tracing::instrument(name = "invoicing.update_customer", skip_all, fields(team_id = tracing::field::Empty, customer_id = %id), err)]
    async fn update_customer(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: CustomerPatch,
    ) -> Result<Customer, InvoicingError> {
        self.admit(team).await?;
        self.repo
            .update_customer(team.team_id(), id, move |customer: Customer| {
                customer.apply(patch)
            })
            .await
    }

    #[tracing::instrument(name = "invoicing.delete_customer", skip_all, fields(team_id = tracing::field::Empty, customer_id = %id), err)]
    async fn delete_customer(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError> {
        self.admit_admin(team).await?;
        self.repo.delete_customer(team.team_id(), id).await
    }

    #[tracing::instrument(name = "invoicing.sites", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, count = tracing::field::Empty), err)]
    async fn sites(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
    ) -> Result<Vec<CustomerSite>, InvoicingError> {
        self.admit(team).await?;
        self.require_customer(team.team_id(), customer_id).await?;
        let limit = i64::try_from(MAX_SITES).unwrap_or(i64::MAX);
        let sites = self.repo.sites(team.team_id(), customer_id, limit).await?;
        record_count(sites.len());
        Ok(sites)
    }

    #[tracing::instrument(name = "invoicing.create_site", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, site_id = tracing::field::Empty), err)]
    async fn create_site(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        site: NewCustomerSite,
    ) -> Result<CustomerSite, InvoicingError> {
        self.admit(team).await?;
        self.require_customer(team.team_id(), customer_id).await?;
        let site = site.into_site(team.team_id(), customer_id, Utc::now())?;
        tracing::Span::current().record("site_id", tracing::field::display(site.id));
        let limit = i64::try_from(MAX_SITES).unwrap_or(i64::MAX);
        let existing = self.repo.sites(team.team_id(), customer_id, limit).await?;
        if existing.len() >= MAX_SITES {
            return Err(InvoicingError::Invalid(format!(
                "a customer has at most {MAX_SITES} sites"
            )));
        }
        self.repo.insert_site(site).await
    }

    #[tracing::instrument(name = "invoicing.update_site", skip_all, fields(team_id = tracing::field::Empty, site_id = %id), err)]
    async fn update_site(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: SitePatch,
    ) -> Result<CustomerSite, InvoicingError> {
        self.admit(team).await?;
        self.repo
            .update_site(team.team_id(), id, move |site: CustomerSite| {
                site.apply(patch)
            })
            .await
    }

    #[tracing::instrument(name = "invoicing.delete_site", skip_all, fields(team_id = tracing::field::Empty, site_id = %id), err)]
    async fn delete_site(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError> {
        self.admit(team).await?;
        self.repo.delete_site(team.team_id(), id).await
    }

    #[tracing::instrument(name = "invoicing.customer_prices", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, count = tracing::field::Empty), err)]
    async fn customer_prices(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
    ) -> Result<Vec<CustomerPrice>, InvoicingError> {
        self.admit(team).await?;
        self.require_customer(team.team_id(), customer_id).await?;
        let limit = i64::try_from(MAX_CUSTOMER_PRICES).unwrap_or(i64::MAX);
        let prices = self
            .repo
            .customer_prices(team.team_id(), customer_id, limit)
            .await?;
        record_count(prices.len());
        Ok(prices)
    }

    #[tracing::instrument(name = "invoicing.set_customer_price", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, product_id = %product_id), err)]
    async fn set_customer_price(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        product_id: Uuid,
        price_minor: i64,
    ) -> Result<CustomerPrice, InvoicingError> {
        self.admit(team).await?;
        self.require_customer(team.team_id(), customer_id).await?;
        self.require_product(team.team_id(), product_id).await?;
        let existing = self
            .repo
            .customer_price(team.team_id(), customer_id, product_id)
            .await?;
        if existing.is_none() {
            let limit = i64::try_from(MAX_CUSTOMER_PRICES).unwrap_or(i64::MAX);
            let prices = self
                .repo
                .customer_prices(team.team_id(), customer_id, limit)
                .await?;
            if prices.len() >= MAX_CUSTOMER_PRICES {
                return Err(InvoicingError::Invalid(format!(
                    "a customer has at most {MAX_CUSTOMER_PRICES} prices"
                )));
            }
        }
        self.repo
            .set_customer_price(CustomerPrice {
                team_id: team.team_id(),
                customer_id,
                product_id,
                price_minor,
                updated_at: Utc::now(),
            })
            .await
    }

    #[tracing::instrument(name = "invoicing.remove_customer_price", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, product_id = %product_id), err)]
    async fn remove_customer_price(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> Result<bool, InvoicingError> {
        self.admit(team).await?;
        self.repo
            .remove_customer_price(team.team_id(), customer_id, product_id)
            .await
    }

    #[tracing::instrument(name = "invoicing.resolve_price", skip_all, fields(team_id = tracing::field::Empty, product_id = %product_id, source = tracing::field::Empty), err)]
    async fn resolve_price(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Option<Uuid>,
        product_id: Uuid,
        line_price: Option<i64>,
    ) -> Result<ResolvedPrice, InvoicingError> {
        self.admit(team).await?;
        let product = self.require_product(team.team_id(), product_id).await?;
        let customer_price = match customer_id {
            Some(customer_id) => {
                self.require_customer(team.team_id(), customer_id).await?;
                self.repo
                    .customer_price(team.team_id(), customer_id, product_id)
                    .await?
                    .map(|price| price.price_minor)
            }
            None => None,
        };
        let resolved = resolve_unit_price(PriceLevels {
            line: line_price,
            recurring_service: None,
            customer_price,
            product_default: product.default_price_minor,
        });
        let source: &'static str = resolved.source.into();
        tracing::Span::current().record("source", source);
        Ok(resolved)
    }
}

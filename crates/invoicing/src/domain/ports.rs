//! What the invoicing service needs from storage and rollout.

use std::future::Future;

use macro_user_id::user_id::MacroUserIdStr;
use uuid::Uuid;

use crate::domain::models::{
    Customer, CustomerPage, CustomerPrice, CustomerQuery, CustomerSite, CustomerStatus,
    InvoicingError, InvoicingSettings, MemberAccess, Product, ProductPage, ProductQuery, TaxRate,
};

/// Whether invoicing (`enable-invoicing`) is rolled out to a person.
/// `async_trait` so the service can hold it as `Arc<dyn InvoicingRollout>`.
#[async_trait::async_trait]
pub trait InvoicingRollout: Send + Sync {
    /// True when the person may use invoicing; any failure to decide is false.
    async fn enabled_for(&self, user_id: &MacroUserIdStr<'_>) -> bool;
}

/// Writes a member's invoicing switch. `team_user` belongs to the teams
/// domain, which writes it the way it writes `crm_access`.
/// `async_trait` so the service can hold it as `Arc<dyn MemberAccessWriter>`.
#[async_trait::async_trait]
pub trait MemberAccessWriter: Send + Sync {
    /// Set `member`'s switch. Under the membership lock, refuses an `actor`
    /// who is not an admin or owner ([`InvoicingError::AdminRequired`]), a
    /// `member` not in the team ([`InvoicingError::NotFound`]), and turning
    /// an admin or owner off ([`InvoicingError::Invalid`]).
    async fn set_invoicing_access(
        &self,
        team_id: Uuid,
        actor: &MacroUserIdStr<'_>,
        member: &str,
        enabled: bool,
    ) -> Result<(), InvoicingError>;
}

/// Finds CRM companies by name. CRM owns company names (`crm_companies`),
/// so the search runs there, under CRM's own access rule.
/// `async_trait` so the service can hold it as `Arc<dyn CompanyNameSearch>`.
#[async_trait::async_trait]
pub trait CompanyNameSearch: Send + Sync {
    /// Of `among`, companies of `team_id`, those whose name or domain holds
    /// `term`, ignoring case. Refuses ([`InvoicingError::AccessDenied`]) a
    /// `user_id` who may not use the team's CRM.
    async fn companies_matching(
        &self,
        team_id: Uuid,
        user_id: &str,
        term: &str,
        among: &[Uuid],
    ) -> Result<Vec<Uuid>, InvoicingError>;
}

/// A change computed from a row's current state, inside the repository's
/// transaction that holds the row.
pub trait Apply<T>: FnOnce(T) -> Result<T, InvoicingError> + Send {}
impl<T, F: FnOnce(T) -> Result<T, InvoicingError> + Send> Apply<T> for F {}

/// Invoicing storage. Every read and write is scoped by team: a row of
/// another team reads as missing. Update methods lock the row, pass it to
/// `apply` and store what it returns, so concurrent changes to different
/// fields both stick. Conflicts (a duplicate name or SKU, a second profile
/// for a company, a rate still in use) are [`InvoicingError::Conflict`].
pub trait InvoicingRepository: Send + Sync + 'static {
    /// Whether the member may use invoicing: their switch, or an admin or
    /// owner role. Read from the primary, uncached.
    fn member_has_access(
        &self,
        team_id: Uuid,
        user_id: &str,
    ) -> impl Future<Output = Result<bool, InvoicingError>> + Send;

    /// Every member's access, by user id.
    fn member_access(
        &self,
        team_id: Uuid,
    ) -> impl Future<Output = Result<Vec<MemberAccess>, InvoicingError>> + Send;

    /// One member's access; `None` when they are not in the team.
    fn member(
        &self,
        team_id: Uuid,
        user_id: &str,
    ) -> impl Future<Output = Result<Option<MemberAccess>, InvoicingError>> + Send;

    /// The team's saved settings; `None` before anyone saved them.
    fn settings(
        &self,
        team_id: Uuid,
    ) -> impl Future<Output = Result<Option<InvoicingSettings>, InvoicingError>> + Send;

    /// Change the team's settings, starting from the defaults if none are
    /// saved.
    fn update_settings(
        &self,
        team_id: Uuid,
        apply: impl Apply<InvoicingSettings>,
    ) -> impl Future<Output = Result<InvoicingSettings, InvoicingError>> + Send;

    /// The team's tax rates by name, at most `limit`.
    fn tax_rates(
        &self,
        team_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<TaxRate>, InvoicingError>> + Send;

    /// One tax rate.
    fn tax_rate(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<TaxRate>, InvoicingError>> + Send;

    /// Store a new tax rate.
    fn insert_tax_rate(
        &self,
        rate: TaxRate,
    ) -> impl Future<Output = Result<TaxRate, InvoicingError>> + Send;

    /// Change a tax rate.
    fn update_tax_rate(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<TaxRate>,
    ) -> impl Future<Output = Result<TaxRate, InvoicingError>> + Send;

    /// Delete a tax rate no product or setting uses.
    fn delete_tax_rate(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// A page of the catalogue by name.
    fn products(
        &self,
        team_id: Uuid,
        query: &ProductQuery,
    ) -> impl Future<Output = Result<ProductPage, InvoicingError>> + Send;

    /// One product.
    fn product(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<Product>, InvoicingError>> + Send;

    /// Store a new product.
    fn insert_product(
        &self,
        product: Product,
    ) -> impl Future<Output = Result<Product, InvoicingError>> + Send;

    /// Change a product, including archiving it.
    fn update_product(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<Product>,
    ) -> impl Future<Output = Result<Product, InvoicingError>> + Send;

    /// Delete a product and its customer prices.
    fn delete_product(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// A page of the team's customers, newest first.
    fn customers(
        &self,
        team_id: Uuid,
        query: &CustomerQuery,
    ) -> impl Future<Output = Result<CustomerPage, InvoicingError>> + Send;

    /// The companies of the team's newest customers, at most `limit`, with
    /// `status` when given.
    fn customer_company_ids(
        &self,
        team_id: Uuid,
        status: Option<CustomerStatus>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<Uuid>, InvoicingError>> + Send;

    /// One customer.
    fn customer(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<Customer>, InvoicingError>> + Send;

    /// The billing profile of a company, if it has one.
    fn customer_for_company(
        &self,
        team_id: Uuid,
        company_id: Uuid,
    ) -> impl Future<Output = Result<Option<Customer>, InvoicingError>> + Send;

    /// Store a new billing profile; a company holds at most one.
    fn insert_customer(
        &self,
        customer: Customer,
    ) -> impl Future<Output = Result<Customer, InvoicingError>> + Send;

    /// Change a billing profile.
    fn update_customer(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<Customer>,
    ) -> impl Future<Output = Result<Customer, InvoicingError>> + Send;

    /// Delete a billing profile with its sites and own prices.
    fn delete_customer(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// A customer's sites by name, at most `limit`.
    fn sites(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<CustomerSite>, InvoicingError>> + Send;

    /// Store a new site.
    fn insert_site(
        &self,
        site: CustomerSite,
    ) -> impl Future<Output = Result<CustomerSite, InvoicingError>> + Send;

    /// Change a site.
    fn update_site(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<CustomerSite>,
    ) -> impl Future<Output = Result<CustomerSite, InvoicingError>> + Send;

    /// Delete a site.
    fn delete_site(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<(), InvoicingError>> + Send;

    /// A customer's own prices, at most `limit`.
    fn customer_prices(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<CustomerPrice>, InvoicingError>> + Send;

    /// A customer's own price for one product.
    fn customer_price(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> impl Future<Output = Result<Option<CustomerPrice>, InvoicingError>> + Send;

    /// Set a customer's price for a product, replacing any.
    fn set_customer_price(
        &self,
        price: CustomerPrice,
    ) -> impl Future<Output = Result<CustomerPrice, InvoicingError>> + Send;

    /// Remove a customer's price; false when there was none.
    fn remove_customer_price(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> impl Future<Output = Result<bool, InvoicingError>> + Send;
}

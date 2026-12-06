use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use entity_access::domain::models::TeamRole;
use macro_user_id::user_id::MacroUserIdStr;

use super::*;
use crate::domain::{
    models::{CustomerStatus, ProductKind},
    pricing::PriceSource,
};

const TEAM: Uuid = Uuid::from_u128(0x10);
const OTHER_TEAM: Uuid = Uuid::from_u128(0x20);
const COMPANY: Uuid = Uuid::from_u128(0x30);
const ADMIN: &str = "macro|admin@example.com";
const MEMBER: &str = "macro|member@example.com";

/// In-memory storage with the repository's team scoping and conflicts.
#[derive(Default)]
struct Store {
    access: HashMap<String, bool>,
    settings: Option<InvoicingSettings>,
    tax_rates: Vec<TaxRate>,
    products: Vec<Product>,
    customers: Vec<Customer>,
    sites: Vec<CustomerSite>,
    prices: Vec<CustomerPrice>,
}

#[derive(Default, Clone)]
struct FakeRepo(Arc<Mutex<Store>>);

impl FakeRepo {
    fn with_access(user: &str, allowed: bool) -> Self {
        let repo = Self::default();
        repo.0
            .lock()
            .unwrap()
            .access
            .insert(user.to_owned(), allowed);
        repo
    }
}

impl InvoicingRepository for FakeRepo {
    async fn member_has_access(
        &self,
        team_id: Uuid,
        user_id: &str,
    ) -> Result<bool, InvoicingError> {
        Ok(team_id == TEAM && self.0.lock().unwrap().access.get(user_id) == Some(&true))
    }

    async fn member_access(&self, _team_id: Uuid) -> Result<Vec<MemberAccess>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .access
            .iter()
            .map(|(user_id, allowed)| MemberAccess {
                user_id: user_id.clone(),
                is_admin: false,
                invoicing_access: *allowed,
            })
            .collect())
    }

    async fn member(
        &self,
        _team_id: Uuid,
        user_id: &str,
    ) -> Result<Option<MemberAccess>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store.access.get(user_id).map(|allowed| MemberAccess {
            user_id: user_id.to_owned(),
            is_admin: false,
            invoicing_access: *allowed,
        }))
    }

    async fn settings(&self, _team_id: Uuid) -> Result<Option<InvoicingSettings>, InvoicingError> {
        Ok(self.0.lock().unwrap().settings.clone())
    }

    async fn update_settings(
        &self,
        team_id: Uuid,
        apply: impl crate::domain::ports::Apply<InvoicingSettings>,
    ) -> Result<InvoicingSettings, InvoicingError> {
        let mut store = self.0.lock().unwrap();
        let current = store
            .settings
            .clone()
            .unwrap_or_else(|| InvoicingSettings::defaults(team_id));
        let updated = apply(current)?;
        store.settings = Some(updated.clone());
        Ok(updated)
    }

    async fn tax_rates(&self, team_id: Uuid, _limit: i64) -> Result<Vec<TaxRate>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .tax_rates
            .iter()
            .filter(|rate| rate.team_id == team_id)
            .cloned()
            .collect())
    }

    async fn tax_rate(&self, team_id: Uuid, id: Uuid) -> Result<Option<TaxRate>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .tax_rates
            .iter()
            .find(|rate| rate.team_id == team_id && rate.id == id)
            .cloned())
    }

    async fn insert_tax_rate(&self, rate: TaxRate) -> Result<TaxRate, InvoicingError> {
        self.0.lock().unwrap().tax_rates.push(rate.clone());
        Ok(rate)
    }

    async fn update_tax_rate(
        &self,
        _team_id: Uuid,
        _id: Uuid,
        _apply: impl crate::domain::ports::Apply<TaxRate>,
    ) -> Result<TaxRate, InvoicingError> {
        Err(InvoicingError::NotFound("tax rate"))
    }

    async fn delete_tax_rate(&self, _team_id: Uuid, _id: Uuid) -> Result<(), InvoicingError> {
        Ok(())
    }

    async fn products(
        &self,
        team_id: Uuid,
        _query: &ProductQuery,
    ) -> Result<ProductPage, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(ProductPage {
            products: store
                .products
                .iter()
                .filter(|product| product.team_id == team_id)
                .cloned()
                .collect(),
            next: None,
        })
    }

    async fn product(&self, team_id: Uuid, id: Uuid) -> Result<Option<Product>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .products
            .iter()
            .find(|product| product.team_id == team_id && product.id == id)
            .cloned())
    }

    async fn insert_product(&self, product: Product) -> Result<Product, InvoicingError> {
        self.0.lock().unwrap().products.push(product.clone());
        Ok(product)
    }

    async fn update_product(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl crate::domain::ports::Apply<Product>,
    ) -> Result<Product, InvoicingError> {
        let mut store = self.0.lock().unwrap();
        let product = store
            .products
            .iter_mut()
            .find(|product| product.team_id == team_id && product.id == id)
            .ok_or(InvoicingError::NotFound("product"))?;
        *product = apply(product.clone())?;
        Ok(product.clone())
    }

    async fn delete_product(&self, _team_id: Uuid, _id: Uuid) -> Result<(), InvoicingError> {
        Ok(())
    }

    async fn customers(
        &self,
        team_id: Uuid,
        query: &CustomerQuery,
    ) -> Result<CustomerPage, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(CustomerPage {
            customers: store
                .customers
                .iter()
                .filter(|customer| customer.team_id == team_id)
                .filter(|customer| {
                    query
                        .company_ids
                        .as_ref()
                        .is_none_or(|ids| ids.contains(&customer.company_id))
                })
                .cloned()
                .collect(),
            next: None,
        })
    }

    async fn customer_company_ids(
        &self,
        team_id: Uuid,
        _status: Option<CustomerStatus>,
        _limit: u16,
    ) -> Result<Vec<Uuid>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .customers
            .iter()
            .filter(|customer| customer.team_id == team_id)
            .map(|customer| customer.company_id)
            .collect())
    }

    async fn customer(&self, team_id: Uuid, id: Uuid) -> Result<Option<Customer>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .customers
            .iter()
            .find(|customer| customer.team_id == team_id && customer.id == id)
            .cloned())
    }

    async fn customer_for_company(
        &self,
        team_id: Uuid,
        company_id: Uuid,
    ) -> Result<Option<Customer>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .customers
            .iter()
            .find(|customer| customer.team_id == team_id && customer.company_id == company_id)
            .cloned())
    }

    async fn insert_customer(&self, customer: Customer) -> Result<Customer, InvoicingError> {
        let mut store = self.0.lock().unwrap();
        if store
            .customers
            .iter()
            .any(|existing| existing.company_id == customer.company_id)
        {
            return Err(InvoicingError::Conflict(
                "this company already has a billing profile".into(),
            ));
        }
        store.customers.push(customer.clone());
        Ok(customer)
    }

    async fn update_customer(
        &self,
        _team_id: Uuid,
        _id: Uuid,
        _apply: impl crate::domain::ports::Apply<Customer>,
    ) -> Result<Customer, InvoicingError> {
        Err(InvoicingError::NotFound("customer"))
    }

    async fn sites(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        _limit: i64,
    ) -> Result<Vec<CustomerSite>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .sites
            .iter()
            .filter(|site| site.team_id == team_id && site.customer_id == customer_id)
            .cloned()
            .collect())
    }

    async fn insert_site(&self, site: CustomerSite) -> Result<CustomerSite, InvoicingError> {
        self.0.lock().unwrap().sites.push(site.clone());
        Ok(site)
    }

    async fn update_site(
        &self,
        _team_id: Uuid,
        _id: Uuid,
        _apply: impl crate::domain::ports::Apply<CustomerSite>,
    ) -> Result<CustomerSite, InvoicingError> {
        Err(InvoicingError::NotFound("site"))
    }

    async fn delete_customer(&self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        let mut store = self.0.lock().unwrap();
        let before = store.customers.len();
        store
            .customers
            .retain(|customer| !(customer.team_id == team_id && customer.id == id));
        if store.customers.len() == before {
            return Err(InvoicingError::NotFound("customer"));
        }
        Ok(())
    }

    async fn delete_site(&self, _team_id: Uuid, _id: Uuid) -> Result<(), InvoicingError> {
        Ok(())
    }

    async fn customer_prices(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        _limit: i64,
    ) -> Result<Vec<CustomerPrice>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .prices
            .iter()
            .filter(|price| price.team_id == team_id && price.customer_id == customer_id)
            .cloned()
            .collect())
    }

    async fn customer_price(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> Result<Option<CustomerPrice>, InvoicingError> {
        let store = self.0.lock().unwrap();
        Ok(store
            .prices
            .iter()
            .find(|price| {
                price.team_id == team_id
                    && price.customer_id == customer_id
                    && price.product_id == product_id
            })
            .cloned())
    }

    async fn set_customer_price(
        &self,
        price: CustomerPrice,
    ) -> Result<CustomerPrice, InvoicingError> {
        let mut store = self.0.lock().unwrap();
        store.prices.retain(|existing| {
            !(existing.customer_id == price.customer_id && existing.product_id == price.product_id)
        });
        store.prices.push(price.clone());
        Ok(price)
    }

    async fn remove_customer_price(
        &self,
        _team_id: Uuid,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> Result<bool, InvoicingError> {
        let mut store = self.0.lock().unwrap();
        let before = store.prices.len();
        store.prices.retain(|existing| {
            !(existing.customer_id == customer_id && existing.product_id == product_id)
        });
        Ok(store.prices.len() < before)
    }
}

/// Step-1 tests never reach invoices; every invoice call is refused.
struct NoInvoices;

fn no_invoices<T>() -> Result<T, InvoicingError> {
    Err(InvoicingError::Unavailable)
}

impl crate::domain::invoice_ports::InvoiceStore for NoInvoices {
    async fn lock_customer(
        &mut self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<Customer>, InvoicingError> {
        no_invoices()
    }
    async fn customer_services(
        &mut self,
        _: Uuid,
        _: Uuid,
        _: i64,
    ) -> Result<Vec<crate::domain::models::RecurringService>, InvoicingError> {
        no_invoices()
    }
    async fn insert_service(
        &mut self,
        _: &crate::domain::models::RecurringService,
    ) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn update_service(
        &mut self,
        _: &crate::domain::models::RecurringService,
    ) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn delete_service(&mut self, _: Uuid, _: Uuid) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn products(&mut self, _: Uuid, _: &[Uuid]) -> Result<Vec<Product>, InvoicingError> {
        no_invoices()
    }
    async fn customer_prices(
        &mut self,
        _: Uuid,
        _: Uuid,
        _: &[Uuid],
    ) -> Result<Vec<CustomerPrice>, InvoicingError> {
        no_invoices()
    }
    async fn site(&mut self, _: Uuid, _: Uuid) -> Result<Option<CustomerSite>, InvoicingError> {
        no_invoices()
    }
    async fn lock_invoice(
        &mut self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<crate::domain::models::Invoice>, InvoicingError> {
        no_invoices()
    }
    async fn lock_open_drafts(
        &mut self,
        _: Uuid,
        _: Uuid,
        _: chrono::NaiveDate,
    ) -> Result<Vec<crate::domain::models::Invoice>, InvoicingError> {
        no_invoices()
    }
    async fn lines(
        &mut self,
        _: Uuid,
        _: Uuid,
        _: i64,
    ) -> Result<Vec<crate::domain::models::InvoiceLine>, InvoicingError> {
        no_invoices()
    }
    async fn billed_periods(
        &mut self,
        _: Uuid,
        _: &[Uuid],
        _: &[chrono::NaiveDate],
    ) -> Result<Vec<crate::domain::invoice_ports::BilledPeriod>, InvoicingError> {
        no_invoices()
    }
    async fn insert_invoice(
        &mut self,
        _: &crate::domain::models::Invoice,
        _: &[crate::domain::models::InvoiceLine],
    ) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn save_invoice(
        &mut self,
        _: i64,
        _: &crate::domain::models::Invoice,
        _: &[crate::domain::models::InvoiceLine],
        _: &[crate::domain::models::InvoiceLine],
    ) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn delete_invoice(&mut self, _: Uuid, _: Uuid) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn insert_event(
        &mut self,
        _: &crate::domain::models::InvoiceEvent,
    ) -> Result<(), InvoicingError> {
        no_invoices()
    }
    async fn commit(self) -> Result<(), InvoicingError> {
        no_invoices()
    }
}

impl InvoiceRepository for FakeRepo {
    type Store = NoInvoices;

    async fn begin(&self) -> Result<NoInvoices, InvoicingError> {
        no_invoices()
    }
    async fn invoices(
        &self,
        _: Uuid,
        _: &crate::domain::models::InvoiceQuery,
    ) -> Result<crate::domain::models::InvoicePage, InvoicingError> {
        no_invoices()
    }
    async fn invoice(
        &self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<crate::domain::models::Invoice>, InvoicingError> {
        no_invoices()
    }
    async fn open_draft(
        &self,
        _: Uuid,
        _: Uuid,
        _: Option<Uuid>,
        _: chrono::NaiveDate,
    ) -> Result<Option<crate::domain::models::Invoice>, InvoicingError> {
        no_invoices()
    }
    async fn invoice_lines(
        &self,
        _: Uuid,
        _: Uuid,
        _: i64,
    ) -> Result<Vec<crate::domain::models::InvoiceLine>, InvoicingError> {
        no_invoices()
    }
    async fn invoice_events(
        &self,
        _: Uuid,
        _: Uuid,
        _: i64,
    ) -> Result<Vec<crate::domain::models::InvoiceEvent>, InvoicingError> {
        no_invoices()
    }
    async fn recurring_services(
        &self,
        _: Uuid,
        _: Uuid,
        _: i64,
    ) -> Result<Vec<crate::domain::models::RecurringService>, InvoicingError> {
        no_invoices()
    }
    async fn recurring_service(
        &self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<crate::domain::models::RecurringService>, InvoicingError> {
        no_invoices()
    }
    async fn drafting_teams(&self, _: Option<Uuid>, _: i64) -> Result<Vec<Uuid>, InvoicingError> {
        no_invoices()
    }
    async fn drafting_customers(
        &self,
        _: Uuid,
        _: Option<Uuid>,
        _: i64,
    ) -> Result<Vec<Uuid>, InvoicingError> {
        no_invoices()
    }
}

struct Rollout(bool);

#[async_trait::async_trait]
impl InvoicingRollout for Rollout {
    async fn enabled_for(&self, _user_id: &MacroUserIdStr<'_>) -> bool {
        self.0
    }
}

/// The teams domain's write, over the same store.
#[async_trait::async_trait]
impl MemberAccessWriter for FakeRepo {
    async fn set_invoicing_access(
        &self,
        _team_id: Uuid,
        _actor: &MacroUserIdStr<'_>,
        member: &str,
        enabled: bool,
    ) -> Result<(), InvoicingError> {
        let mut store = self.0.lock().unwrap();
        let allowed = store
            .access
            .get_mut(member)
            .ok_or(InvoicingError::NotFound("team member"))?;
        *allowed = enabled;
        Ok(())
    }
}

/// CRM's company names, as the search adapter reads them. Only `ADMIN`
/// may use the CRM.
struct CompanyNames(Vec<(Uuid, &'static str)>);

#[async_trait::async_trait]
impl CompanyNameSearch for CompanyNames {
    async fn companies_matching(
        &self,
        _team_id: Uuid,
        user_id: &str,
        term: &str,
        among: &[Uuid],
    ) -> Result<Vec<Uuid>, InvoicingError> {
        if user_id != ADMIN {
            return Err(InvoicingError::AccessDenied);
        }
        let term = term.to_lowercase();
        Ok(self
            .0
            .iter()
            .filter(|(id, name)| among.contains(id) && name.to_lowercase().contains(&term))
            .map(|(id, _)| *id)
            .collect())
    }
}

fn service(repo: FakeRepo, enabled: bool) -> InvoicingServiceImpl<FakeRepo> {
    InvoicingServiceImpl::new(
        repo.clone(),
        Arc::new(Rollout(enabled)),
        Arc::new(repo),
        Arc::new(CompanyNames(Vec::new())),
    )
}

fn admin() -> InvoicingTeamReceipt {
    InvoicingTeamReceipt::dangerously_for(TEAM, ADMIN, TeamRole::Admin)
}

fn member() -> InvoicingTeamReceipt {
    InvoicingTeamReceipt::dangerously_for(TEAM, MEMBER, TeamRole::Member)
}

fn new_product(name: &str, price: i64) -> NewProduct {
    NewProduct {
        kind: ProductKind::Service,
        sku: None,
        name: name.into(),
        unit: None,
        default_price_minor: price,
        cost_minor: None,
        tax_rate_id: None,
        default_interval_months: None,
        default_bill_in_advance: false,
        stock_tracked: false,
        serialised: false,
        xero_account_code: None,
        xero_item_code: None,
    }
}

#[tokio::test]
async fn every_call_fails_closed_when_the_rollout_is_off() {
    let service = service(FakeRepo::with_access(MEMBER, true), false);

    assert!(matches!(
        service.settings(&admin()).await,
        Err(InvoicingError::Unavailable)
    ));
    assert!(matches!(
        service
            .create_product(&member(), new_product("Support", 100))
            .await,
        Err(InvoicingError::Unavailable)
    ));
    assert_eq!(
        service.viewer_access(&admin()).await.unwrap(),
        ViewerAccess {
            available: false,
            has_access: false,
            is_admin: false,
        }
    );
}

#[tokio::test]
async fn a_member_needs_the_switch_and_an_admin_never_does() {
    let without = service(FakeRepo::with_access(MEMBER, false), true);
    assert!(matches!(
        without
            .products(
                &member(),
                ProductQuery {
                    search: None,
                    include_archived: false,
                    after: None,
                    limit: 50,
                }
            )
            .await,
        Err(InvoicingError::AccessDenied)
    ));
    assert!(without.settings(&admin()).await.is_ok());

    let with = service(FakeRepo::with_access(MEMBER, true), true);
    let product = with
        .create_product(&member(), new_product("Support", 12_500))
        .await
        .unwrap();
    assert_eq!(product.team_id, TEAM);
    assert_eq!(
        with.viewer_access(&member()).await.unwrap(),
        ViewerAccess {
            available: true,
            has_access: true,
            is_admin: false,
        }
    );
}

#[tokio::test]
async fn settings_tax_rates_and_member_access_need_an_admin() {
    let service = service(FakeRepo::with_access(MEMBER, true), true);

    assert!(matches!(
        service
            .update_settings(
                &member(),
                SettingsPatch {
                    due_day: Some(15),
                    ..SettingsPatch::default()
                }
            )
            .await,
        Err(InvoicingError::AdminRequired)
    ));
    assert!(matches!(
        service
            .create_tax_rate(
                &member(),
                NewTaxRate {
                    name: "Standard".into(),
                    rate_basis_points: 2000,
                    xero_tax_type: None,
                }
            )
            .await,
        Err(InvoicingError::AdminRequired)
    ));
    assert!(matches!(
        service.set_member_access(&member(), MEMBER, false).await,
        Err(InvoicingError::AdminRequired)
    ));

    let settings = service
        .update_settings(
            &admin(),
            SettingsPatch {
                due_day: Some(15),
                ..SettingsPatch::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(settings.due_day.get(), 15);
    let changed = service
        .set_member_access(&admin(), MEMBER, false)
        .await
        .unwrap();
    assert!(!changed.has_access());
    assert!(matches!(
        service.settings(&member()).await,
        Err(InvoicingError::AccessDenied)
    ));
}

#[tokio::test]
async fn a_default_tax_rate_must_be_one_of_the_teams() {
    let service = service(FakeRepo::default(), true);
    let result = service
        .update_settings(
            &admin(),
            SettingsPatch {
                default_tax_rate_id: Some(Some(Uuid::from_u128(0x99))),
                ..SettingsPatch::default()
            },
        )
        .await;
    assert!(matches!(result, Err(InvoicingError::NotFound("tax rate"))));
}

#[tokio::test]
async fn a_billing_profile_is_set_up_once_and_only_for_the_callers_team() {
    let service = service(FakeRepo::default(), true);

    let other = CompanyReceipt::dangerously_for(COMPANY, OTHER_TEAM);
    assert!(matches!(
        service
            .create_customer(&admin(), &other, NewCustomer::default())
            .await,
        Err(InvoicingError::NotFound("company"))
    ));

    let company = CompanyReceipt::dangerously_for(COMPANY, TEAM);
    let customer = service
        .create_customer(
            &admin(),
            &company,
            NewCustomer {
                billing_email_to: vec![" Accounts@Example.com ".into()],
                ..NewCustomer::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(customer.company_id, COMPANY);
    assert_eq!(customer.status, CustomerStatus::Active);
    assert_eq!(customer.billing_email_to, vec!["accounts@example.com"]);

    assert!(matches!(
        service
            .create_customer(&admin(), &company, NewCustomer::default())
            .await,
        Err(InvoicingError::Conflict(_))
    ));
    assert_eq!(
        service
            .company_customer(&admin(), &company)
            .await
            .unwrap()
            .map(|found| found.id),
        Some(customer.id)
    );
}

#[tokio::test]
async fn price_resolution_uses_the_customer_price_before_the_product_default() {
    let service = service(FakeRepo::default(), true);
    let product = service
        .create_product(&admin(), new_product("Managed backup", 5_000))
        .await
        .unwrap();
    let customer = service
        .create_customer(
            &admin(),
            &CompanyReceipt::dangerously_for(COMPANY, TEAM),
            NewCustomer::default(),
        )
        .await
        .unwrap();

    let default = service
        .resolve_price(&admin(), Some(customer.id), product.id, None)
        .await
        .unwrap();
    assert_eq!(default.unit_price_minor, 5_000);
    assert_eq!(default.source, PriceSource::ProductDefault);

    service
        .set_customer_price(&admin(), customer.id, product.id, 4_250)
        .await
        .unwrap();
    let customer_price = service
        .resolve_price(&admin(), Some(customer.id), product.id, None)
        .await
        .unwrap();
    assert_eq!(customer_price.unit_price_minor, 4_250);
    assert_eq!(customer_price.source, PriceSource::CustomerPrice);

    let typed = service
        .resolve_price(&admin(), Some(customer.id), product.id, Some(3_000))
        .await
        .unwrap();
    assert_eq!(typed.source, PriceSource::Line);

    assert!(
        service
            .remove_customer_price(&admin(), customer.id, product.id)
            .await
            .unwrap()
    );
    let without_customer = service
        .resolve_price(&admin(), None, product.id, None)
        .await
        .unwrap();
    assert_eq!(without_customer.source, PriceSource::ProductDefault);
}

#[tokio::test]
async fn a_customer_price_needs_the_teams_customer_and_product() {
    let service = service(FakeRepo::default(), true);
    let customer = service
        .create_customer(
            &admin(),
            &CompanyReceipt::dangerously_for(COMPANY, TEAM),
            NewCustomer::default(),
        )
        .await
        .unwrap();
    assert!(matches!(
        service
            .set_customer_price(&admin(), customer.id, Uuid::from_u128(0x77), 100)
            .await,
        Err(InvoicingError::NotFound("product"))
    ));
    assert!(matches!(
        service
            .customer_prices(&admin(), Uuid::from_u128(0x78))
            .await,
        Err(InvoicingError::NotFound("customer"))
    ));
}

#[tokio::test]
async fn only_an_admin_deletes_a_billing_profile_and_the_company_can_set_up_again() {
    let service = service(FakeRepo::with_access(MEMBER, true), true);
    let company = CompanyReceipt::dangerously_for(COMPANY, TEAM);
    let customer = service
        .create_customer(&member(), &company, NewCustomer::default())
        .await
        .unwrap();
    assert!(matches!(
        service.delete_customer(&member(), customer.id).await,
        Err(InvoicingError::AdminRequired)
    ));

    service
        .delete_customer(&admin(), customer.id)
        .await
        .unwrap();
    assert_eq!(
        service.company_customer(&admin(), &company).await.unwrap(),
        None
    );
    service
        .create_customer(&admin(), &company, NewCustomer::default())
        .await
        .unwrap();
}

#[tokio::test]
async fn archiving_twice_keeps_the_first_time_and_restoring_clears_it() {
    let service = service(FakeRepo::default(), true);
    let product = service
        .create_product(&admin(), new_product("Router", 9_900))
        .await
        .unwrap();

    let archived = service
        .set_product_archived(&admin(), product.id, true)
        .await
        .unwrap();
    let first = archived.archived_at.unwrap();
    let again = service
        .set_product_archived(&admin(), product.id, true)
        .await
        .unwrap();
    assert_eq!(again.archived_at, Some(first));

    let restored = service
        .set_product_archived(&admin(), product.id, false)
        .await
        .unwrap();
    assert_eq!(restored.archived_at, None);
}

#[tokio::test]
async fn a_customer_search_lists_only_customers_whose_company_name_matches() {
    let other_company = Uuid::from_u128(0x31);
    let repo = FakeRepo::with_access(MEMBER, true);
    let service = InvoicingServiceImpl::new(
        repo.clone(),
        Arc::new(Rollout(true)),
        Arc::new(repo),
        Arc::new(CompanyNames(vec![
            (COMPANY, "Alder Joinery"),
            (other_company, "Birch Plumbing"),
            (Uuid::from_u128(0x32), "Alder Unbilled"),
        ])),
    );
    for company in [COMPANY, other_company] {
        service
            .create_customer(
                &admin(),
                &CompanyReceipt::dangerously_for(company, TEAM),
                NewCustomer::default(),
            )
            .await
            .unwrap();
    }
    let query = |search: &str| CustomerQuery {
        status: None,
        after: None,
        limit: 50,
        search: Some(search.into()),
        company_ids: None,
    };

    let found = service.customers(&admin(), query(" alder ")).await.unwrap();
    assert_eq!(
        found
            .customers
            .iter()
            .map(|customer| customer.company_id)
            .collect::<Vec<_>>(),
        [COMPANY]
    );
    let blank = service.customers(&admin(), query("  ")).await.unwrap();
    assert_eq!(blank.customers.len(), 2);
    assert!(matches!(
        service.customers(&member(), query("alder")).await,
        Err(InvoicingError::AccessDenied)
    ));
}

//! Postgres storage for invoicing. Every query is scoped by `team_id`, and
//! references between invoicing tables carry it in their foreign keys, so
//! one team's row can never name another's.

mod access;
mod catalogue;
mod customers;
mod invoice_store;
mod invoices;
mod settings;

#[cfg(test)]
mod test;

use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

pub use invoice_store::PgInvoiceStore;

use crate::domain::{
    invoice_ports::InvoiceRepository,
    models::{
        Customer, CustomerPage, CustomerPrice, CustomerQuery, CustomerSite, CustomerStatus,
        Invoice, InvoiceEvent, InvoiceLine, InvoicePage, InvoiceQuery, InvoicingError,
        InvoicingSettings, MemberAccess, Product, ProductPage, ProductQuery, RecurringService,
        TaxRate,
    },
    ports::{Apply, InvoicingRepository},
};

/// [`InvoicingRepository`] over the MacroDB primary: settings and access are
/// read right after they change, so nothing here reads a replica.
#[derive(Clone)]
pub struct PgInvoicingRepository {
    pool: PgPool,
}

impl PgInvoicingRepository {
    /// Storage over the MacroDB primary pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// A database failure the caller can't act on.
fn storage(error: sqlx::Error) -> InvoicingError {
    InvoicingError::internal(error)
}

/// A stored value the domain rejects: the row was written outside it.
fn corrupt(what: &'static str) -> InvoicingError {
    InvoicingError::Internal(
        rootcause::report!("stored invoicing value is invalid: {what}").into_dynamic(),
    )
}

/// Which constraint a failed write broke, when it was one the caller can fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Violation {
    Unique,
    ForeignKey,
}

fn violation(error: &sqlx::Error) -> Option<Violation> {
    let sqlx::Error::Database(database) = error else {
        return None;
    };
    match database.code().as_deref() {
        Some("23505") => Some(Violation::Unique),
        Some("23503") => Some(Violation::ForeignKey),
        _ => None,
    }
}

impl InvoicingRepository for PgInvoicingRepository {
    async fn member_has_access(
        &self,
        team_id: Uuid,
        user_id: &str,
    ) -> Result<bool, InvoicingError> {
        access::member_has_access(&self.pool, team_id, user_id).await
    }

    async fn member_access(&self, team_id: Uuid) -> Result<Vec<MemberAccess>, InvoicingError> {
        access::member_access(&self.pool, team_id).await
    }

    async fn member(
        &self,
        team_id: Uuid,
        user_id: &str,
    ) -> Result<Option<MemberAccess>, InvoicingError> {
        access::member(&self.pool, team_id, user_id).await
    }

    async fn settings(&self, team_id: Uuid) -> Result<Option<InvoicingSettings>, InvoicingError> {
        settings::settings(&self.pool, team_id).await
    }

    async fn update_settings(
        &self,
        team_id: Uuid,
        apply: impl Apply<InvoicingSettings>,
    ) -> Result<InvoicingSettings, InvoicingError> {
        settings::update_settings(&self.pool, team_id, apply).await
    }

    async fn tax_rates(&self, team_id: Uuid, limit: i64) -> Result<Vec<TaxRate>, InvoicingError> {
        catalogue::tax_rates(&self.pool, team_id, limit).await
    }

    async fn tax_rate(&self, team_id: Uuid, id: Uuid) -> Result<Option<TaxRate>, InvoicingError> {
        catalogue::tax_rate(&self.pool, team_id, id).await
    }

    async fn insert_tax_rate(&self, rate: TaxRate) -> Result<TaxRate, InvoicingError> {
        catalogue::insert_tax_rate(&self.pool, rate).await
    }

    async fn update_tax_rate(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<TaxRate>,
    ) -> Result<TaxRate, InvoicingError> {
        catalogue::update_tax_rate(&self.pool, team_id, id, apply).await
    }

    async fn delete_tax_rate(&self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        catalogue::delete_tax_rate(&self.pool, team_id, id).await
    }

    async fn products(
        &self,
        team_id: Uuid,
        query: &ProductQuery,
    ) -> Result<ProductPage, InvoicingError> {
        catalogue::products(&self.pool, team_id, query).await
    }

    async fn product(&self, team_id: Uuid, id: Uuid) -> Result<Option<Product>, InvoicingError> {
        catalogue::product(&self.pool, team_id, id).await
    }

    async fn insert_product(&self, product: Product) -> Result<Product, InvoicingError> {
        catalogue::insert_product(&self.pool, product).await
    }

    async fn update_product(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<Product>,
    ) -> Result<Product, InvoicingError> {
        catalogue::update_product(&self.pool, team_id, id, apply).await
    }

    async fn delete_product(&self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        catalogue::delete_product(&self.pool, team_id, id).await
    }

    async fn customers(
        &self,
        team_id: Uuid,
        query: &CustomerQuery,
    ) -> Result<CustomerPage, InvoicingError> {
        customers::customers(&self.pool, team_id, query).await
    }

    async fn customer_company_ids(
        &self,
        team_id: Uuid,
        status: Option<CustomerStatus>,
        limit: u16,
    ) -> Result<Vec<Uuid>, InvoicingError> {
        customers::customer_company_ids(&self.pool, team_id, status, limit).await
    }

    async fn customer(&self, team_id: Uuid, id: Uuid) -> Result<Option<Customer>, InvoicingError> {
        customers::customer(&self.pool, team_id, id).await
    }

    async fn customer_for_company(
        &self,
        team_id: Uuid,
        company_id: Uuid,
    ) -> Result<Option<Customer>, InvoicingError> {
        customers::customer_for_company(&self.pool, team_id, company_id).await
    }

    async fn insert_customer(&self, customer: Customer) -> Result<Customer, InvoicingError> {
        customers::insert_customer(&self.pool, customer).await
    }

    async fn update_customer(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<Customer>,
    ) -> Result<Customer, InvoicingError> {
        customers::update_customer(&self.pool, team_id, id, apply).await
    }

    async fn sites(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> Result<Vec<CustomerSite>, InvoicingError> {
        customers::sites(&self.pool, team_id, customer_id, limit).await
    }

    async fn insert_site(&self, site: CustomerSite) -> Result<CustomerSite, InvoicingError> {
        customers::insert_site(&self.pool, site).await
    }

    async fn update_site(
        &self,
        team_id: Uuid,
        id: Uuid,
        apply: impl Apply<CustomerSite>,
    ) -> Result<CustomerSite, InvoicingError> {
        customers::update_site(&self.pool, team_id, id, apply).await
    }

    async fn delete_customer(&self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        customers::delete_customer(&self.pool, team_id, id).await
    }

    async fn delete_site(&self, team_id: Uuid, id: Uuid) -> Result<(), InvoicingError> {
        customers::delete_site(&self.pool, team_id, id).await
    }

    async fn customer_prices(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> Result<Vec<CustomerPrice>, InvoicingError> {
        customers::customer_prices(&self.pool, team_id, customer_id, limit).await
    }

    async fn customer_price(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> Result<Option<CustomerPrice>, InvoicingError> {
        customers::customer_price(&self.pool, team_id, customer_id, product_id).await
    }

    async fn set_customer_price(
        &self,
        price: CustomerPrice,
    ) -> Result<CustomerPrice, InvoicingError> {
        customers::set_customer_price(&self.pool, price).await
    }

    async fn remove_customer_price(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        product_id: Uuid,
    ) -> Result<bool, InvoicingError> {
        customers::remove_customer_price(&self.pool, team_id, customer_id, product_id).await
    }
}

impl InvoiceRepository for PgInvoicingRepository {
    type Store = PgInvoiceStore;

    async fn begin(&self) -> Result<PgInvoiceStore, InvoicingError> {
        PgInvoiceStore::begin(&self.pool).await
    }

    async fn invoices(
        &self,
        team_id: Uuid,
        query: &InvoiceQuery,
    ) -> Result<InvoicePage, InvoicingError> {
        invoices::invoices(&self.pool, team_id, query).await
    }

    async fn invoice(&self, team_id: Uuid, id: Uuid) -> Result<Option<Invoice>, InvoicingError> {
        invoices::invoice(&self.pool, team_id, id).await
    }

    async fn open_draft(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        site_id: Option<Uuid>,
        issue_date: NaiveDate,
    ) -> Result<Option<Invoice>, InvoicingError> {
        invoices::open_draft(&self.pool, team_id, customer_id, site_id, issue_date).await
    }

    async fn invoice_lines(
        &self,
        team_id: Uuid,
        invoice_id: Uuid,
        limit: i64,
    ) -> Result<Vec<InvoiceLine>, InvoicingError> {
        let mut conn = self.pool.acquire().await.map_err(storage)?;
        invoices::invoice_lines(&mut conn, team_id, invoice_id, limit).await
    }

    async fn invoice_events(
        &self,
        team_id: Uuid,
        invoice_id: Uuid,
        limit: i64,
    ) -> Result<Vec<InvoiceEvent>, InvoicingError> {
        invoices::invoice_events(&self.pool, team_id, invoice_id, limit).await
    }

    async fn recurring_services(
        &self,
        team_id: Uuid,
        customer_id: Uuid,
        limit: i64,
    ) -> Result<Vec<RecurringService>, InvoicingError> {
        let mut conn = self.pool.acquire().await.map_err(storage)?;
        invoices::recurring_services(&mut conn, team_id, customer_id, limit).await
    }

    async fn recurring_service(
        &self,
        team_id: Uuid,
        id: Uuid,
    ) -> Result<Option<RecurringService>, InvoicingError> {
        invoices::recurring_service(&self.pool, team_id, id).await
    }

    async fn drafting_teams(
        &self,
        after: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Uuid>, InvoicingError> {
        invoices::drafting_teams(&self.pool, after, limit).await
    }

    async fn drafting_customers(
        &self,
        team_id: Uuid,
        after: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Uuid>, InvoicingError> {
        invoices::drafting_customers(&self.pool, team_id, after, limit).await
    }
}

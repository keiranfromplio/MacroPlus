//! Billing profiles on CRM companies, their sites and customer prices.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    DueDay, InvoicingError, email_list, optional_long, optional_short, page_size, required_name,
};

/// Whether a customer is billed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum CustomerStatus {
    /// Billed.
    Active,
    /// Kept but not billed.
    Inactive,
}

/// A billing profile: a CRM company the team bills. One per company.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Customer {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// The CRM company billed. A merge moves the profile to the company that
    /// stays, so this always names a live company.
    pub company_id: Uuid,
    /// Invoice recipients.
    pub billing_email_to: Vec<String>,
    /// Invoice copies.
    pub billing_email_cc: Vec<String>,
    /// Billing address, one line per row.
    pub billing_address: Option<String>,
    /// Tax or VAT number.
    pub tax_number: Option<String>,
    /// Due day overriding the team's.
    pub due_day: Option<DueDay>,
    /// One invoice per site instead of one per customer.
    pub invoice_per_site: bool,
    /// Whether the customer is billed.
    pub status: CustomerStatus,
    /// Xero contact id.
    pub xero_contact_id: Option<String>,
    /// When the profile was set up.
    pub created_at: DateTime<Utc>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

/// The billing details of a new profile.
#[derive(Debug, Clone, Default)]
pub struct NewCustomer {
    /// Invoice recipients.
    pub billing_email_to: Vec<String>,
    /// Invoice copies.
    pub billing_email_cc: Vec<String>,
    /// Billing address.
    pub billing_address: Option<String>,
    /// Tax number.
    pub tax_number: Option<String>,
    /// Due day overriding the team's.
    pub due_day: Option<u8>,
    /// One invoice per site.
    pub invoice_per_site: bool,
}

impl NewCustomer {
    /// The validated profile for `company_id` in `team_id`, with a new id.
    pub fn into_customer(
        self,
        team_id: Uuid,
        company_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Customer, InvoicingError> {
        Ok(Customer {
            id: Uuid::now_v7(),
            team_id,
            company_id,
            billing_email_to: email_list("billing emails", self.billing_email_to)?,
            billing_email_cc: email_list("billing copies", self.billing_email_cc)?,
            billing_address: optional_long("billing address", self.billing_address)?,
            tax_number: optional_short("tax number", self.tax_number)?,
            due_day: self.due_day.map(DueDay::new).transpose()?,
            invoice_per_site: self.invoice_per_site,
            status: CustomerStatus::Active,
            xero_contact_id: None,
            created_at: now,
            updated_at: now,
        })
    }
}

/// A change to a billing profile; `None` leaves a field, and for an
/// optional field `Some(None)` clears it.
#[derive(Debug, Clone, Default)]
pub struct CustomerPatch {
    /// Invoice recipients.
    pub billing_email_to: Option<Vec<String>>,
    /// Invoice copies.
    pub billing_email_cc: Option<Vec<String>>,
    /// Billing address.
    pub billing_address: Option<Option<String>>,
    /// Tax number.
    pub tax_number: Option<Option<String>>,
    /// Due day override.
    pub due_day: Option<Option<u8>>,
    /// One invoice per site.
    pub invoice_per_site: Option<bool>,
    /// Billed or not.
    pub status: Option<CustomerStatus>,
}

impl Customer {
    /// The profile with `patch` applied and validated.
    pub fn apply(mut self, patch: CustomerPatch) -> Result<Self, InvoicingError> {
        if let Some(to) = patch.billing_email_to {
            self.billing_email_to = email_list("billing emails", to)?;
        }
        if let Some(cc) = patch.billing_email_cc {
            self.billing_email_cc = email_list("billing copies", cc)?;
        }
        if let Some(address) = patch.billing_address {
            self.billing_address = optional_long("billing address", address)?;
        }
        if let Some(tax_number) = patch.tax_number {
            self.tax_number = optional_short("tax number", tax_number)?;
        }
        if let Some(due_day) = patch.due_day {
            self.due_day = due_day.map(DueDay::new).transpose()?;
        }
        if let Some(per_site) = patch.invoice_per_site {
            self.invoice_per_site = per_site;
        }
        if let Some(status) = patch.status {
            self.status = status;
        }
        Ok(self)
    }
}

/// Where the next page of customers starts: after this one, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerCursor {
    /// The customer's set-up time.
    pub created_at: DateTime<Utc>,
    /// The customer's id.
    pub id: Uuid,
}

/// A page of the team's customers, newest first.
#[derive(Debug, Clone)]
pub struct CustomerQuery {
    /// Only customers with this status.
    pub status: Option<CustomerStatus>,
    /// Start after this customer.
    pub after: Option<CustomerCursor>,
    /// Page size, 1 to [`super::MAX_PAGE_SIZE`].
    pub limit: u16,
    /// Only customers whose CRM company name or domain contains this,
    /// ignoring case. Absent or blank lists every customer.
    pub search: Option<String>,
    /// Only the customers of these companies. The service sets it from
    /// `search`; callers leave it `None`.
    pub company_ids: Option<Vec<Uuid>>,
}

impl CustomerQuery {
    /// The query with its size checked.
    pub fn validated(mut self) -> Result<Self, InvoicingError> {
        self.limit = page_size(self.limit)?;
        Ok(self)
    }
}

/// One page of customers.
#[derive(Debug, Clone)]
pub struct CustomerPage {
    /// The customers, newest first.
    pub customers: Vec<Customer>,
    /// Where the next page starts; `None` on the last page.
    pub next: Option<CustomerCursor>,
}

/// A customer's site: a label on lines, or its own invoice when the customer
/// bills per site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerSite {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// The customer.
    pub customer_id: Uuid,
    /// Name, unique per customer.
    pub name: String,
    /// Address.
    pub address: Option<String>,
    /// Recipients for this site's invoices; `None` uses the customer's.
    pub billing_email_to: Option<Vec<String>>,
    /// Copies for this site's invoices; `None` uses the customer's.
    pub billing_email_cc: Option<Vec<String>>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

/// A site to add.
#[derive(Debug, Clone, Default)]
pub struct NewCustomerSite {
    /// Name.
    pub name: String,
    /// Address.
    pub address: Option<String>,
    /// Own recipients.
    pub billing_email_to: Option<Vec<String>>,
    /// Own copies.
    pub billing_email_cc: Option<Vec<String>>,
}

impl NewCustomerSite {
    /// The validated site of `customer_id`, with a new id.
    pub fn into_site(
        self,
        team_id: Uuid,
        customer_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<CustomerSite, InvoicingError> {
        Ok(CustomerSite {
            id: Uuid::now_v7(),
            team_id,
            customer_id,
            name: required_name("site name", &self.name)?,
            address: optional_long("site address", self.address)?,
            billing_email_to: own_emails("site billing emails", self.billing_email_to)?,
            billing_email_cc: own_emails("site billing copies", self.billing_email_cc)?,
            updated_at: now,
        })
    }
}

/// A site's own list; an empty list falls back to the customer's like none.
fn own_emails(
    field: &str,
    values: Option<Vec<String>>,
) -> Result<Option<Vec<String>>, InvoicingError> {
    let Some(values) = values else {
        return Ok(None);
    };
    let emails = email_list(field, values)?;
    Ok((!emails.is_empty()).then_some(emails))
}

/// A change to a site; `None` leaves a field, and for an optional field
/// `Some(None)` clears it.
#[derive(Debug, Clone, Default)]
pub struct SitePatch {
    /// Name.
    pub name: Option<String>,
    /// Address.
    pub address: Option<Option<String>>,
    /// Own recipients.
    pub billing_email_to: Option<Option<Vec<String>>>,
    /// Own copies.
    pub billing_email_cc: Option<Option<Vec<String>>>,
}

impl CustomerSite {
    /// The site with `patch` applied and validated.
    pub fn apply(mut self, patch: SitePatch) -> Result<Self, InvoicingError> {
        if let Some(name) = patch.name {
            self.name = required_name("site name", &name)?;
        }
        if let Some(address) = patch.address {
            self.address = optional_long("site address", address)?;
        }
        if let Some(to) = patch.billing_email_to {
            self.billing_email_to = own_emails("site billing emails", to)?;
        }
        if let Some(cc) = patch.billing_email_cc {
            self.billing_email_cc = own_emails("site billing copies", cc)?;
        }
        Ok(self)
    }
}

/// A customer's own price for a product, before tax, in minor units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerPrice {
    /// Owning team.
    pub team_id: Uuid,
    /// The customer.
    pub customer_id: Uuid,
    /// The product.
    pub product_id: Uuid,
    /// The price.
    pub price_minor: i64,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

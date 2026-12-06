//! Invoicing records, the changes callers ask for, and their validation.
//!
//! Money is integer minor units of the team's currency (`i64`, cents), tax
//! rates basis points (`u16`, 2000 = 20%). Nothing here is a float.

mod catalogue;
mod customers;
mod invoices;
mod recurring;
mod settings;

#[cfg(test)]
mod test;

pub use catalogue::{
    NewProduct, NewTaxRate, Product, ProductCursor, ProductKind, ProductPage, ProductPatch,
    ProductQuery, TaxRate, TaxRatePatch,
};
pub use customers::{
    Customer, CustomerCursor, CustomerPage, CustomerPatch, CustomerPrice, CustomerQuery,
    CustomerSite, CustomerStatus, NewCustomer, NewCustomerSite, SitePatch,
};
pub(crate) use invoices::line_description;
pub use invoices::{
    Invoice, InvoiceCursor, InvoiceEvent, InvoiceEventKind, InvoiceHeaderPatch, InvoiceLine,
    InvoicePage, InvoiceQuery, InvoiceStatus, InvoiceTotals, InvoiceWithLines, LineAmounts,
    LineCharge, LineKind, LinePatch, LinePeriod, NewInvoiceLine, Quantity, invoice_totals,
};
pub use recurring::{
    NewRecurringService, RecurringService, RecurringServicePatch, RecurringStatus, ServiceInterval,
};
pub use settings::{CurrencyCode, DueDay, InvoicingSettings, SettingsPatch};

use uuid::Uuid;

/// Why an invoicing call failed.
#[derive(Debug, thiserror::Error)]
pub enum InvoicingError {
    /// Invoicing is not rolled out to the caller (`enable-invoicing`), or
    /// whether it is could not be read.
    #[error("invoicing is not available")]
    Unavailable,
    /// The caller is not a team member with invoicing access.
    #[error("you do not have access to invoicing")]
    AccessDenied,
    /// The change needs the team admin or owner role.
    #[error("this change needs the team admin or owner role")]
    AdminRequired,
    /// The addressed record is missing or belongs to another team.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The request is malformed.
    #[error("{0}")]
    Invalid(String),
    /// The change conflicts with stored state.
    #[error("{0}")]
    Conflict(String),
    /// Storage or another dependency failed.
    #[error("internal error")]
    Internal(rootcause::Report),
}

impl InvoicingError {
    /// Wrap a dependency failure.
    pub fn internal(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Internal(rootcause::Report::new(error).into_dynamic())
    }

    /// The error's kind, the only part of it spans and logs record.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::AccessDenied => "access_denied",
            Self::AdminRequired => "admin_required",
            Self::NotFound(_) => "not_found",
            Self::Invalid(_) => "invalid",
            Self::Conflict(_) => "conflict",
            Self::Internal(_) => "internal",
        }
    }
}

/// Longest name (product, tax rate, site) in characters.
pub const MAX_NAME_CHARS: usize = 200;
/// Longest free text (addresses, template fields) in characters.
pub const MAX_TEXT_CHARS: usize = 4000;
/// Most addresses in one billing email list.
pub const MAX_EMAILS: usize = 20;
/// Largest page of products or customers.
pub const MAX_PAGE_SIZE: u16 = 200;
/// Most customers a name search looks through, newest first.
pub const MAX_SEARCHED_CUSTOMERS: u16 = 10_000;
/// Most tax rates a team keeps.
pub const MAX_TAX_RATES: usize = 200;
/// Most sites one customer has.
pub const MAX_SITES: usize = 500;
/// Most customer prices one customer has.
pub const MAX_CUSTOMER_PRICES: usize = 2000;
/// Most recurring services one customer has.
pub const MAX_RECURRING_SERVICES: usize = 500;
/// Most lines on one invoice.
pub const MAX_INVOICE_LINES: usize = 500;
/// Most audit events read for one invoice.
pub const MAX_INVOICE_EVENTS: usize = 500;

/// A required name: trimmed, not empty, at most [`MAX_NAME_CHARS`].
pub(crate) fn required_name(field: &str, value: &str) -> Result<String, InvoicingError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(InvoicingError::Invalid(format!("{field} is required")));
    }
    if value.chars().count() > MAX_NAME_CHARS {
        return Err(InvoicingError::Invalid(format!(
            "{field} must be at most {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(value.to_owned())
}

/// Optional short text: trimmed, blank is absent, at most [`MAX_NAME_CHARS`].
pub(crate) fn optional_short(
    field: &str,
    value: Option<String>,
) -> Result<Option<String>, InvoicingError> {
    optional_text(field, value, MAX_NAME_CHARS)
}

/// Optional long text: trimmed, blank is absent, at most [`MAX_TEXT_CHARS`].
pub(crate) fn optional_long(
    field: &str,
    value: Option<String>,
) -> Result<Option<String>, InvoicingError> {
    optional_text(field, value, MAX_TEXT_CHARS)
}

fn optional_text(
    field: &str,
    value: Option<String>,
    max: usize,
) -> Result<Option<String>, InvoicingError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > max {
        return Err(InvoicingError::Invalid(format!(
            "{field} must be at most {max} characters"
        )));
    }
    Ok(Some(value.to_owned()))
}

/// A billing email list: trimmed, lowercased, deduplicated, each a valid
/// address, at most [`MAX_EMAILS`].
pub(crate) fn email_list(field: &str, values: Vec<String>) -> Result<Vec<String>, InvoicingError> {
    let mut emails: Vec<String> = Vec::with_capacity(values.len());
    for value in values {
        let email = value.trim().to_lowercase();
        if email.is_empty() {
            continue;
        }
        if !email_validator::is_valid_email(&email) {
            return Err(InvoicingError::Invalid(format!(
                "{field} holds an invalid email address"
            )));
        }
        if !emails.contains(&email) {
            emails.push(email);
        }
    }
    if emails.len() > MAX_EMAILS {
        return Err(InvoicingError::Invalid(format!(
            "{field} holds more than {MAX_EMAILS} addresses"
        )));
    }
    Ok(emails)
}

/// A page size within `1..=MAX_PAGE_SIZE`.
pub(crate) fn page_size(limit: u16) -> Result<u16, InvoicingError> {
    if (1..=MAX_PAGE_SIZE).contains(&limit) {
        Ok(limit)
    } else {
        Err(InvoicingError::Invalid(format!(
            "page size must be between 1 and {MAX_PAGE_SIZE}"
        )))
    }
}

/// A member's invoicing access, as an admin manages it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberAccess {
    /// The member's Macro user id.
    pub user_id: String,
    /// Whether the member is a team admin or owner, who always have access.
    pub is_admin: bool,
    /// The stored switch; admins and owners have access whatever it says.
    pub invoicing_access: bool,
}

impl MemberAccess {
    /// Whether the member may use invoicing.
    pub fn has_access(&self) -> bool {
        self.is_admin || self.invoicing_access
    }
}

/// The ids a span records for a team-scoped call.
pub(crate) fn record_team(team_id: Uuid) {
    tracing::Span::current().record("team_id", tracing::field::display(team_id));
}

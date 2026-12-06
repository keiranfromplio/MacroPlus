//! A team's invoicing settings.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

use super::{InvoicingError, optional_long, optional_short, required_name};

/// A three-letter ISO 4217 currency code, upper case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrencyCode(String);

impl CurrencyCode {
    /// Parse a code such as `usd` or `EUR`.
    pub fn parse(value: &str) -> Result<Self, InvoicingError> {
        let code = value.trim().to_ascii_uppercase();
        let valid = code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase());
        if valid {
            Ok(Self(code))
        } else {
            Err(InvoicingError::Invalid(
                "currency must be a three-letter ISO 4217 code".into(),
            ))
        }
    }

    /// The code.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The day of the month an invoice is due, 1 to 28 so every month has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DueDay(u8);

impl DueDay {
    /// The default: the 20th.
    pub const DEFAULT: Self = Self(20);

    /// A day of the month from 1 to 28.
    pub fn new(day: u8) -> Result<Self, InvoicingError> {
        if (1..=28).contains(&day) {
            Ok(Self(day))
        } else {
            Err(InvoicingError::Invalid(
                "due day must be between 1 and 28".into(),
            ))
        }
    }

    /// The day.
    pub fn get(self) -> u8 {
        self.0
    }
}

/// A team's invoicing settings. A team that never saved any reads the
/// defaults ([`InvoicingSettings::defaults`]).
#[derive(Debug, Clone, PartialEq)]
pub struct InvoicingSettings {
    /// The team.
    pub team_id: Uuid,
    /// Whether the team has switched invoicing on.
    pub enabled: bool,
    /// The team's currency; unset until an admin chooses one.
    pub currency: Option<CurrencyCode>,
    /// The IANA time zone invoice dates use; unset until chosen.
    pub time_zone: Option<Tz>,
    /// The rate a product without its own uses.
    pub default_tax_rate_id: Option<Uuid>,
    /// Text before an invoice number.
    pub number_prefix: String,
    /// The number the next approved invoice takes.
    pub next_number: i64,
    /// The day of the month invoices are due.
    pub due_day: DueDay,
    /// The name invoice emails are sent as.
    pub sender_name: Option<String>,
    /// The address invoice emails are sent from.
    pub sender_email: Option<String>,
    /// The address customers reply to.
    pub reply_to: Option<String>,
    /// Text above an invoice's lines.
    pub template_intro: Option<String>,
    /// Text at the foot of an invoice.
    pub template_footer: Option<String>,
    /// How to pay, printed on the invoice.
    pub payment_details: Option<String>,
    /// The member whose Xero connection the team uses.
    pub xero_holder_user_id: Option<String>,
    /// The Xero organisation.
    pub xero_tenant_id: Option<String>,
    /// The Xero account sales post to by default.
    pub xero_sales_account_code: Option<String>,
    /// When the settings were last saved; `None` for defaults never saved.
    pub updated_at: Option<DateTime<Utc>>,
}

impl InvoicingSettings {
    /// A team's settings before anyone saves them.
    pub fn defaults(team_id: Uuid) -> Self {
        Self {
            team_id,
            enabled: false,
            currency: None,
            time_zone: None,
            default_tax_rate_id: None,
            number_prefix: "INV-".into(),
            next_number: 1,
            due_day: DueDay::DEFAULT,
            sender_name: None,
            sender_email: None,
            reply_to: None,
            template_intro: None,
            template_footer: None,
            payment_details: None,
            xero_holder_user_id: None,
            xero_tenant_id: None,
            xero_sales_account_code: None,
            updated_at: None,
        }
    }

    /// The settings with `patch` applied and validated. Switching invoicing
    /// on needs a currency and a time zone.
    pub fn apply(mut self, patch: SettingsPatch) -> Result<Self, InvoicingError> {
        if let Some(enabled) = patch.enabled {
            self.enabled = enabled;
        }
        if let Some(currency) = patch.currency {
            self.currency = currency.as_deref().map(CurrencyCode::parse).transpose()?;
        }
        if let Some(time_zone) = patch.time_zone {
            self.time_zone = time_zone
                .as_deref()
                .map(|zone| {
                    zone.trim().parse::<Tz>().map_err(|_| {
                        InvoicingError::Invalid("time zone must be an IANA zone name".into())
                    })
                })
                .transpose()?;
        }
        if let Some(default_tax_rate_id) = patch.default_tax_rate_id {
            self.default_tax_rate_id = default_tax_rate_id;
        }
        if let Some(prefix) = patch.number_prefix {
            self.number_prefix = number_prefix(&prefix)?;
        }
        if let Some(next_number) = patch.next_number {
            if next_number < 1 {
                return Err(InvoicingError::Invalid(
                    "next number must be at least 1".into(),
                ));
            }
            self.next_number = next_number;
        }
        if let Some(due_day) = patch.due_day {
            self.due_day = DueDay::new(due_day)?;
        }
        if let Some(sender_name) = patch.sender_name {
            self.sender_name = optional_short("sender name", sender_name)?;
        }
        if let Some(sender_email) = patch.sender_email {
            self.sender_email = email_address("sender address", sender_email)?;
        }
        if let Some(reply_to) = patch.reply_to {
            self.reply_to = email_address("reply-to address", reply_to)?;
        }
        if let Some(intro) = patch.template_intro {
            self.template_intro = optional_long("intro", intro)?;
        }
        if let Some(footer) = patch.template_footer {
            self.template_footer = optional_long("footer", footer)?;
        }
        if let Some(payment_details) = patch.payment_details {
            self.payment_details = optional_long("payment details", payment_details)?;
        }
        if let Some(holder) = patch.xero_holder_user_id {
            self.xero_holder_user_id = optional_short("Xero connection holder", holder)?;
        }
        if let Some(tenant) = patch.xero_tenant_id {
            self.xero_tenant_id = optional_short("Xero organisation", tenant)?;
        }
        if let Some(code) = patch.xero_sales_account_code {
            self.xero_sales_account_code = optional_short("Xero sales account code", code)?;
        }

        let configured = self.currency.is_some() && self.time_zone.is_some();
        if self.enabled && !configured {
            return Err(InvoicingError::Invalid(
                "choose a currency and a time zone before turning invoicing on".into(),
            ));
        }
        Ok(self)
    }
}

/// An invoice number prefix: may be empty, at most 20 characters, no spaces
/// at either end.
fn number_prefix(value: &str) -> Result<String, InvoicingError> {
    let prefix = value.trim();
    if prefix.chars().count() > 20 {
        return Err(InvoicingError::Invalid(
            "number prefix must be at most 20 characters".into(),
        ));
    }
    if prefix.is_empty() {
        return Ok(String::new());
    }
    required_name("number prefix", prefix)
}

/// An optional email address, stored lowercased.
fn email_address(
    field: &str,
    value: Option<String>,
) -> Result<Option<String>, InvoicingError> {
    let Some(address) = optional_short(field, value)? else {
        return Ok(None);
    };
    let address = address.to_lowercase();
    if email_validator::is_valid_email(&address) {
        Ok(Some(address))
    } else {
        Err(InvoicingError::Invalid(format!(
            "{field} is not a valid email address"
        )))
    }
}

/// A change to a team's settings. `None` leaves a field; for an optional
/// field, `Some(None)` clears it.
#[derive(Debug, Clone, Default)]
pub struct SettingsPatch {
    /// Switch invoicing on or off.
    pub enabled: Option<bool>,
    /// Currency code.
    pub currency: Option<Option<String>>,
    /// IANA time zone name.
    pub time_zone: Option<Option<String>>,
    /// Default tax rate.
    pub default_tax_rate_id: Option<Option<Uuid>>,
    /// Invoice number prefix.
    pub number_prefix: Option<String>,
    /// The next invoice number.
    pub next_number: Option<i64>,
    /// Due day of the month.
    pub due_day: Option<u8>,
    /// Sender name.
    pub sender_name: Option<Option<String>>,
    /// Sender address.
    pub sender_email: Option<Option<String>>,
    /// Reply-to address.
    pub reply_to: Option<Option<String>>,
    /// Template intro.
    pub template_intro: Option<Option<String>>,
    /// Template footer.
    pub template_footer: Option<Option<String>>,
    /// Payment details.
    pub payment_details: Option<Option<String>>,
    /// Xero connection holder.
    pub xero_holder_user_id: Option<Option<String>>,
    /// Xero organisation.
    pub xero_tenant_id: Option<Option<String>>,
    /// Default Xero sales account code.
    pub xero_sales_account_code: Option<Option<String>>,
}

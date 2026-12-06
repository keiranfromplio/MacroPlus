//! Recurring services: what a customer is billed for every 1, 3 or 12 months.

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use super::{InvoicingError, Product, Quantity, optional_short};
use crate::domain::schedule::ServiceSchedule;

/// How often a recurring service bills, in months.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceInterval {
    /// Every month.
    Monthly,
    /// Every three months.
    Quarterly,
    /// Every twelve months.
    Annual,
}

impl ServiceInterval {
    /// The interval of `months`: 1, 3 or 12.
    pub fn from_months(months: u8) -> Result<Self, InvoicingError> {
        match months {
            1 => Ok(Self::Monthly),
            3 => Ok(Self::Quarterly),
            12 => Ok(Self::Annual),
            _ => Err(InvoicingError::Invalid(
                "interval must be 1, 3 or 12 months".into(),
            )),
        }
    }

    /// The interval in months.
    pub fn months(self) -> u8 {
        match self {
            Self::Monthly => 1,
            Self::Quarterly => 3,
            Self::Annual => 12,
        }
    }
}

/// Whether a recurring service bills.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum RecurringStatus {
    /// Bills on its dates.
    Active,
    /// Kept, but bills nothing until resumed.
    Paused,
}

/// A service a customer is billed for on a schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringService {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// The customer billed.
    pub customer_id: Uuid,
    /// The site: its own invoice for a customer billed per site, otherwise a
    /// label on the line.
    pub site_id: Option<Uuid>,
    /// The product billed.
    pub product_id: Uuid,
    /// Line text; `None` uses the product's name.
    pub description: Option<String>,
    /// Quantity billed each period.
    pub quantity: Quantity,
    /// Unit price overriding the customer's and the product's, minor units.
    pub price_override_minor: Option<i64>,
    /// How often it bills.
    pub interval: ServiceInterval,
    /// Bill the period about to start instead of the one just ended.
    pub bill_in_advance: bool,
    /// First day of service.
    pub start_date: NaiveDate,
    /// Last day of service; its period is billed, later ones are not.
    pub end_date: Option<NaiveDate>,
    /// Whether it bills.
    pub status: RecurringStatus,
    /// When it was added.
    pub created_at: DateTime<Utc>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl RecurringService {
    /// The dates the service bills on.
    pub fn schedule(&self) -> ServiceSchedule {
        ServiceSchedule {
            start_date: self.start_date,
            end_date: self.end_date,
            interval_months: u32::from(self.interval.months()),
            bill_in_advance: self.bill_in_advance,
        }
    }

    /// The service with `patch` applied and validated.
    pub fn apply(mut self, patch: RecurringServicePatch) -> Result<Self, InvoicingError> {
        if let Some(site_id) = patch.site_id {
            self.site_id = site_id;
        }
        if let Some(description) = patch.description {
            self.description = optional_short("description", description)?;
        }
        if let Some(quantity) = patch.quantity {
            self.quantity = quantity;
        }
        if let Some(price) = patch.price_override_minor {
            self.price_override_minor = price;
        }
        if let Some(months) = patch.interval_months {
            self.interval = ServiceInterval::from_months(months)?;
        }
        if let Some(advance) = patch.bill_in_advance {
            self.bill_in_advance = advance;
        }
        if let Some(start) = patch.start_date {
            self.start_date = start;
        }
        if let Some(end) = patch.end_date {
            self.end_date = end;
        }
        if let Some(status) = patch.status {
            self.status = status;
        }
        self.validated()
    }

    fn validated(self) -> Result<Self, InvoicingError> {
        if !self.quantity.is_positive() {
            return Err(InvoicingError::Invalid(
                "a recurring service's quantity must be above zero".into(),
            ));
        }
        if self.end_date.is_some_and(|end| end < self.start_date) {
            return Err(InvoicingError::Invalid(
                "a recurring service can't end before it starts".into(),
            ));
        }
        Ok(self)
    }
}

/// A recurring service to add.
#[derive(Debug, Clone)]
pub struct NewRecurringService {
    /// The customer.
    pub customer_id: Uuid,
    /// The site.
    pub site_id: Option<Uuid>,
    /// The product.
    pub product_id: Uuid,
    /// Line text; `None` uses the product's name.
    pub description: Option<String>,
    /// Quantity per period.
    pub quantity: Quantity,
    /// Unit price override, minor units.
    pub price_override_minor: Option<i64>,
    /// 1, 3 or 12; `None` uses the product's default, else monthly.
    pub interval_months: Option<u8>,
    /// `None` uses the product's default.
    pub bill_in_advance: Option<bool>,
    /// First day of service.
    pub start_date: NaiveDate,
    /// Last day of service.
    pub end_date: Option<NaiveDate>,
}

impl NewRecurringService {
    /// The validated service of `product`, with a new id.
    pub fn into_service(
        self,
        product: &Product,
        now: DateTime<Utc>,
    ) -> Result<RecurringService, InvoicingError> {
        let months = self
            .interval_months
            .or(product.default_interval_months)
            .unwrap_or(1);
        RecurringService {
            id: Uuid::now_v7(),
            team_id: product.team_id,
            customer_id: self.customer_id,
            site_id: self.site_id,
            product_id: product.id,
            description: optional_short("description", self.description)?,
            quantity: self.quantity,
            price_override_minor: self.price_override_minor,
            interval: ServiceInterval::from_months(months)?,
            bill_in_advance: self
                .bill_in_advance
                .unwrap_or(product.default_bill_in_advance),
            start_date: self.start_date,
            end_date: self.end_date,
            status: RecurringStatus::Active,
            created_at: now,
            updated_at: now,
        }
        .validated()
    }
}

/// A change to a recurring service; `None` leaves a field, and for an
/// optional field `Some(None)` clears it. The customer and product are fixed.
#[derive(Debug, Clone, Default)]
pub struct RecurringServicePatch {
    /// Site.
    pub site_id: Option<Option<Uuid>>,
    /// Line text.
    pub description: Option<Option<String>>,
    /// Quantity.
    pub quantity: Option<Quantity>,
    /// Unit price override.
    pub price_override_minor: Option<Option<i64>>,
    /// Interval in months.
    pub interval_months: Option<u8>,
    /// Bill in advance.
    pub bill_in_advance: Option<bool>,
    /// First day of service.
    pub start_date: Option<NaiveDate>,
    /// Last day of service; setting it ends the service.
    pub end_date: Option<Option<NaiveDate>>,
    /// Active or paused.
    pub status: Option<RecurringStatus>,
}

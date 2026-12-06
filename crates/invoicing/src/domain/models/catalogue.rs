//! Tax rates and the product catalogue.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{InvoicingError, optional_short, page_size, required_name};

/// A tax rate a team charges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxRate {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// Name shown on lines, such as "Standard".
    pub name: String,
    /// The rate in basis points: 2000 is 20%.
    pub rate_basis_points: u16,
    /// The matching Xero tax type, such as `OUTPUT2`.
    pub xero_tax_type: Option<String>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

/// Highest tax rate in basis points: 100%.
const MAX_RATE_BASIS_POINTS: u16 = 10_000;

fn rate(basis_points: u16) -> Result<u16, InvoicingError> {
    if basis_points <= MAX_RATE_BASIS_POINTS {
        Ok(basis_points)
    } else {
        Err(InvoicingError::Invalid(
            "tax rate must be between 0 and 10000 basis points".into(),
        ))
    }
}

/// A tax rate to create.
#[derive(Debug, Clone)]
pub struct NewTaxRate {
    /// Name.
    pub name: String,
    /// Rate in basis points.
    pub rate_basis_points: u16,
    /// Xero tax type.
    pub xero_tax_type: Option<String>,
}

impl NewTaxRate {
    /// The validated rate for `team_id`, with a new id.
    pub fn into_tax_rate(
        self,
        team_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<TaxRate, InvoicingError> {
        Ok(TaxRate {
            id: Uuid::now_v7(),
            team_id,
            name: required_name("tax rate name", &self.name)?,
            rate_basis_points: rate(self.rate_basis_points)?,
            xero_tax_type: optional_short("Xero tax type", self.xero_tax_type)?,
            updated_at: now,
        })
    }
}

/// A change to a tax rate; `None` leaves a field.
#[derive(Debug, Clone, Default)]
pub struct TaxRatePatch {
    /// Name.
    pub name: Option<String>,
    /// Rate in basis points.
    pub rate_basis_points: Option<u16>,
    /// Xero tax type; `Some(None)` clears it.
    pub xero_tax_type: Option<Option<String>>,
}

impl TaxRate {
    /// The rate with `patch` applied and validated.
    pub fn apply(mut self, patch: TaxRatePatch) -> Result<Self, InvoicingError> {
        if let Some(name) = patch.name {
            self.name = required_name("tax rate name", &name)?;
        }
        if let Some(basis_points) = patch.rate_basis_points {
            self.rate_basis_points = rate(basis_points)?;
        }
        if let Some(tax_type) = patch.xero_tax_type {
            self.xero_tax_type = optional_short("Xero tax type", tax_type)?;
        }
        Ok(self)
    }
}

/// What a product is.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::AsRefStr,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::EnumIter,
)]
#[strum(serialize_all = "snake_case")]
pub enum ProductKind {
    /// A service, one-off or recurring.
    Service,
    /// A physical item.
    Physical,
    /// A labour rate.
    Labour,
}

/// Recurring intervals a product may default to, in months.
const INTERVAL_MONTHS: [u8; 3] = [1, 3, 12];

fn interval(months: Option<u8>) -> Result<Option<u8>, InvoicingError> {
    match months {
        Some(months) if !INTERVAL_MONTHS.contains(&months) => Err(InvoicingError::Invalid(
            "default interval must be 1, 3 or 12 months".into(),
        )),
        months => Ok(months),
    }
}

/// A catalogue product: a service, physical item or labour rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// What it is.
    pub kind: ProductKind,
    /// Stock-keeping unit, unique in the team.
    pub sku: Option<String>,
    /// Name.
    pub name: String,
    /// Unit sold, such as "hour" or "each".
    pub unit: Option<String>,
    /// Price before tax, in minor units.
    pub default_price_minor: i64,
    /// Cost, in minor units.
    pub cost_minor: Option<i64>,
    /// Tax rate; `None` is the team's default.
    pub tax_rate_id: Option<Uuid>,
    /// Interval a recurring service of this product defaults to, in months.
    pub default_interval_months: Option<u8>,
    /// Whether a recurring service of this product bills in advance by default.
    pub default_bill_in_advance: bool,
    /// Whether stock is counted.
    pub stock_tracked: bool,
    /// Whether each unit carries a serial number; only stock-tracked products.
    pub serialised: bool,
    /// Xero account code.
    pub xero_account_code: Option<String>,
    /// Xero item code.
    pub xero_item_code: Option<String>,
    /// When it was archived; archived products stay on old invoices.
    pub archived_at: Option<DateTime<Utc>>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl Product {
    fn validated(self) -> Result<Self, InvoicingError> {
        if self.serialised && !self.stock_tracked {
            return Err(InvoicingError::Invalid(
                "only a stock-tracked product can be serialised".into(),
            ));
        }
        if self.kind != ProductKind::Physical && self.stock_tracked {
            return Err(InvoicingError::Invalid(
                "only a physical product can be stock-tracked".into(),
            ));
        }
        Ok(self)
    }

    /// The product with `patch` applied and validated.
    pub fn apply(mut self, patch: ProductPatch) -> Result<Self, InvoicingError> {
        if let Some(kind) = patch.kind {
            self.kind = kind;
        }
        if let Some(sku) = patch.sku {
            self.sku = optional_short("SKU", sku)?;
        }
        if let Some(name) = patch.name {
            self.name = required_name("product name", &name)?;
        }
        if let Some(unit) = patch.unit {
            self.unit = optional_short("unit", unit)?;
        }
        if let Some(price) = patch.default_price_minor {
            self.default_price_minor = price;
        }
        if let Some(cost) = patch.cost_minor {
            self.cost_minor = cost;
        }
        if let Some(tax_rate_id) = patch.tax_rate_id {
            self.tax_rate_id = tax_rate_id;
        }
        if let Some(months) = patch.default_interval_months {
            self.default_interval_months = interval(months)?;
        }
        if let Some(advance) = patch.default_bill_in_advance {
            self.default_bill_in_advance = advance;
        }
        if let Some(stock_tracked) = patch.stock_tracked {
            self.stock_tracked = stock_tracked;
        }
        if let Some(serialised) = patch.serialised {
            self.serialised = serialised;
        }
        if let Some(code) = patch.xero_account_code {
            self.xero_account_code = optional_short("Xero account code", code)?;
        }
        if let Some(code) = patch.xero_item_code {
            self.xero_item_code = optional_short("Xero item code", code)?;
        }
        self.validated()
    }
}

/// A product to create.
#[derive(Debug, Clone)]
pub struct NewProduct {
    /// What it is.
    pub kind: ProductKind,
    /// SKU.
    pub sku: Option<String>,
    /// Name.
    pub name: String,
    /// Unit.
    pub unit: Option<String>,
    /// Price before tax, in minor units.
    pub default_price_minor: i64,
    /// Cost, in minor units.
    pub cost_minor: Option<i64>,
    /// Tax rate; `None` is the team's default.
    pub tax_rate_id: Option<Uuid>,
    /// Default recurring interval in months: 1, 3 or 12.
    pub default_interval_months: Option<u8>,
    /// Bill in advance by default.
    pub default_bill_in_advance: bool,
    /// Count stock.
    pub stock_tracked: bool,
    /// Serial numbers.
    pub serialised: bool,
    /// Xero account code.
    pub xero_account_code: Option<String>,
    /// Xero item code.
    pub xero_item_code: Option<String>,
}

impl NewProduct {
    /// The validated product for `team_id`, with a new id.
    pub fn into_product(
        self,
        team_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Product, InvoicingError> {
        Product {
            id: Uuid::now_v7(),
            team_id,
            kind: self.kind,
            sku: optional_short("SKU", self.sku)?,
            name: required_name("product name", &self.name)?,
            unit: optional_short("unit", self.unit)?,
            default_price_minor: self.default_price_minor,
            cost_minor: self.cost_minor,
            tax_rate_id: self.tax_rate_id,
            default_interval_months: interval(self.default_interval_months)?,
            default_bill_in_advance: self.default_bill_in_advance,
            stock_tracked: self.stock_tracked,
            serialised: self.serialised,
            xero_account_code: optional_short("Xero account code", self.xero_account_code)?,
            xero_item_code: optional_short("Xero item code", self.xero_item_code)?,
            archived_at: None,
            updated_at: now,
        }
        .validated()
    }
}

/// A change to a product; `None` leaves a field, and for an optional field
/// `Some(None)` clears it. Archiving has its own call.
#[derive(Debug, Clone, Default)]
pub struct ProductPatch {
    /// Kind.
    pub kind: Option<ProductKind>,
    /// SKU.
    pub sku: Option<Option<String>>,
    /// Name.
    pub name: Option<String>,
    /// Unit.
    pub unit: Option<Option<String>>,
    /// Default price.
    pub default_price_minor: Option<i64>,
    /// Cost.
    pub cost_minor: Option<Option<i64>>,
    /// Tax rate.
    pub tax_rate_id: Option<Option<Uuid>>,
    /// Default interval in months.
    pub default_interval_months: Option<Option<u8>>,
    /// Bill in advance by default.
    pub default_bill_in_advance: Option<bool>,
    /// Count stock.
    pub stock_tracked: Option<bool>,
    /// Serial numbers.
    pub serialised: Option<bool>,
    /// Xero account code.
    pub xero_account_code: Option<Option<String>>,
    /// Xero item code.
    pub xero_item_code: Option<Option<String>>,
}

/// Where the catalogue's next page starts: after this product in name order.
/// The key is the database's `lower(name)`, so the page and its cursor
/// compare names the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductCursor {
    /// The product's name as the database lowercases it.
    pub name_key: String,
    /// The product's id.
    pub id: Uuid,
}

/// A page of the catalogue, by name.
#[derive(Debug, Clone)]
pub struct ProductQuery {
    /// Only products whose name or SKU contains this, ignoring case.
    pub search: Option<String>,
    /// Include archived products.
    pub include_archived: bool,
    /// Start after this product.
    pub after: Option<ProductCursor>,
    /// Page size, 1 to [`super::MAX_PAGE_SIZE`].
    pub limit: u16,
}

impl ProductQuery {
    /// The query with its search trimmed and its size checked.
    pub fn validated(mut self) -> Result<Self, InvoicingError> {
        self.limit = page_size(self.limit)?;
        self.search = optional_short("search", self.search)?;
        Ok(self)
    }
}

/// One page of products.
#[derive(Debug, Clone)]
pub struct ProductPage {
    /// The products, by name.
    pub products: Vec<Product>,
    /// Where the next page starts; `None` on the last page.
    pub next: Option<ProductCursor>,
}

//! Invoices, their lines and totals, and the audit trail.
//!
//! Every invoice is a draft in this step; [`InvoiceStatus`] already names the
//! states approval, sending and payment will move it through.

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use super::{CurrencyCode, InvoicingError, optional_short, page_size};

/// Largest quantity magnitude in thousandths: `NUMERIC(12,3)` holds nine
/// whole digits.
const MAX_QUANTITY_THOUSANDTHS: i64 = 999_999_999_999;

/// Thousandths in one unit.
const THOUSANDTHS: i64 = 1000;

/// A quantity with up to three decimals, held exactly as thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quantity(i64);

/// Sign, whole digits, decimals and the end of input.
type QuantityParts<'a> = (Option<char>, &'a str, Option<&'a str>, &'a str);

impl Quantity {
    /// One unit.
    pub const ONE: Self = Self(THOUSANDTHS);

    /// A quantity of `thousandths`, within `NUMERIC(12,3)`.
    pub fn from_thousandths(thousandths: i64) -> Result<Self, InvoicingError> {
        if thousandths.abs() > MAX_QUANTITY_THOUSANDTHS {
            return Err(InvoicingError::Invalid(
                "quantity must be below one billion".into(),
            ));
        }
        Ok(Self(thousandths))
    }

    /// Parse a decimal such as `2`, `-1.5` or `0.125`.
    pub fn parse(value: &str) -> Result<Self, InvoicingError> {
        let invalid = || {
            InvoicingError::Invalid("quantity must be a number with at most three decimals".into())
        };
        use nom::{
            Parser as _,
            bytes::complete::take_while_m_n,
            character::complete::{char, digit1},
            combinator::{eof, opt},
            sequence::preceded,
        };

        // An optional minus, whole digits, then up to three decimals.
        let parsed: nom::IResult<&str, QuantityParts<'_>> = (
            opt(char('-')),
            digit1,
            opt(preceded(
                char('.'),
                take_while_m_n(1, 3, |c: char| c.is_ascii_digit()),
            )),
            eof,
        )
            .parse(value.trim());
        let (_, (sign, whole, fraction, _)) = parsed.map_err(|_| invalid())?;
        let negative = sign.is_some();
        let fraction = fraction.unwrap_or("");
        if whole.len() > 9 {
            return Err(InvoicingError::Invalid(
                "quantity must be below one billion".into(),
            ));
        }
        let whole: i64 = whole.parse().map_err(|_| invalid())?;
        let fraction: i64 = if fraction.is_empty() {
            0
        } else {
            let padded = format!("{fraction:0<3}");
            padded.parse().map_err(|_| invalid())?
        };
        let magnitude = whole * THOUSANDTHS + fraction;
        Self::from_thousandths(if negative { -magnitude } else { magnitude })
    }

    /// The quantity in thousandths.
    pub fn thousandths(self) -> i64 {
        self.0
    }

    /// Whether it is above zero.
    pub fn is_positive(self) -> bool {
        self.0 > 0
    }
}

/// Shortest exact decimal: `2`, `1.5`, `0.125`.
impl std::fmt::Display for Quantity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let whole = magnitude / 1000;
        let fraction = magnitude % 1000;
        if fraction == 0 {
            return write!(f, "{sign}{whole}");
        }
        let fraction = format!("{fraction:03}");
        write!(f, "{sign}{whole}.{}", fraction.trim_end_matches('0'))
    }
}

/// Where an invoice is in its life. Only drafts exist until approval is
/// built; the rest are named so stored rows and the API already fit them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum InvoiceStatus {
    /// Being prepared: lines and prices change.
    Draft,
    /// Numbered and frozen.
    Approved,
    /// Emailed to the customer.
    Sent,
    /// Partly paid.
    PartPaid,
    /// Paid.
    Paid,
    /// Cancelled after approval.
    Void,
}

/// An invoice's sums, in minor units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InvoiceTotals {
    /// Sum of line amounts before tax.
    pub subtotal_minor: i64,
    /// Sum of line taxes, each rounded on its line.
    pub tax_minor: i64,
    /// Subtotal plus tax.
    pub total_minor: i64,
}

/// An invoice. Customer details, number and PDF are added at approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invoice {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// The customer billed.
    pub customer_id: Uuid,
    /// The site, for a customer billed per site.
    pub site_id: Option<Uuid>,
    /// Where it is in its life.
    pub status: InvoiceStatus,
    /// Made by a person with any date, outside the monthly drafting.
    pub one_off: bool,
    /// The date it is issued.
    pub issue_date: NaiveDate,
    /// The date it is due.
    pub due_date: NaiveDate,
    /// The team's currency when it was drafted.
    pub currency: CurrencyCode,
    /// Its sums, kept equal to its lines'.
    pub totals: InvoiceTotals,
    /// Increases with every change; a change names the version it read.
    pub row_version: i64,
    /// When it was drafted.
    pub created_at: DateTime<Utc>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
}

impl Invoice {
    /// Refuse a change to anything but a draft, or to a version other than
    /// the one the caller read.
    pub fn check_editable(&self, expected_version: i64) -> Result<(), InvoicingError> {
        if self.status != InvoiceStatus::Draft {
            return Err(InvoicingError::Conflict(
                "only a draft invoice can change".into(),
            ));
        }
        if self.row_version != expected_version {
            return Err(InvoicingError::Conflict(
                "the invoice changed since you loaded it; reload and try again".into(),
            ));
        }
        Ok(())
    }
}

/// What a line is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum LineKind {
    /// A recurring service's period, kept by drafting.
    Recurring,
    /// A product or one-off service.
    Product,
    /// Labour; later linked to tasks.
    Labour,
    /// Text only, no amount.
    Text,
}

/// The first and last day a recurring line bills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinePeriod {
    /// First day.
    pub start: NaiveDate,
    /// Last day.
    pub end: NaiveDate,
}

/// The quantity, unit price and tax of a line that has an amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCharge {
    /// Quantity.
    pub quantity: Quantity,
    /// Unit price before tax, minor units.
    pub unit_price_minor: i64,
    /// The tax rate applied, if any.
    pub tax_rate_id: Option<Uuid>,
    /// The rate's basis points when the line was priced; `None` is untaxed.
    pub tax_basis_points: Option<u16>,
}

/// One line's amounts, in minor units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineAmounts {
    /// Quantity times unit price, rounded half away from zero.
    pub subtotal_minor: i64,
    /// Tax on the subtotal, rounded on the line.
    pub tax_minor: i64,
}

/// Divide rounding half away from zero; `divisor` is positive.
fn div_round(value: i128, divisor: i128) -> i128 {
    let half = divisor / 2;
    if value >= 0 {
        (value + half) / divisor
    } else {
        (value - half) / divisor
    }
}

fn too_large() -> InvoicingError {
    InvoicingError::Invalid("the amount is too large".into())
}

impl LineCharge {
    /// The line's subtotal and tax.
    pub fn amounts(&self) -> Result<LineAmounts, InvoicingError> {
        let product = i128::from(self.quantity.thousandths()) * i128::from(self.unit_price_minor);
        let subtotal = div_round(product, i128::from(THOUSANDTHS));
        let tax = div_round(
            subtotal * i128::from(self.tax_basis_points.unwrap_or(0)),
            10_000,
        );
        Ok(LineAmounts {
            subtotal_minor: i64::try_from(subtotal).map_err(|_| too_large())?,
            tax_minor: i64::try_from(tax).map_err(|_| too_large())?,
        })
    }
}

/// A line on an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceLine {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// The invoice.
    pub invoice_id: Uuid,
    /// Order on the invoice, ascending.
    pub position: i32,
    /// What it is.
    pub kind: LineKind,
    /// The site it is for.
    pub site_id: Option<Uuid>,
    /// The recurring service, on a recurring line.
    pub recurring_service_id: Option<Uuid>,
    /// The period billed, on a recurring line.
    pub period: Option<LinePeriod>,
    /// The product.
    pub product_id: Option<Uuid>,
    /// Text shown on the invoice.
    pub description: String,
    /// The amount; `None` on a text line.
    pub charge: Option<LineCharge>,
    /// A recurring line a person changed, which no longer follows its service.
    pub hand_edited: bool,
    /// The task this labour came from; set by a later step.
    pub task_id: Option<Uuid>,
}

impl InvoiceLine {
    /// The line's amounts; zero for a text line.
    pub fn amounts(&self) -> Result<LineAmounts, InvoicingError> {
        self.charge
            .map(|charge| charge.amounts())
            .transpose()
            .map(Option::unwrap_or_default)
    }
}

/// The invoice totals of `lines`: the one place they are computed.
pub fn invoice_totals(lines: &[InvoiceLine]) -> Result<InvoiceTotals, InvoicingError> {
    let mut subtotal: i64 = 0;
    let mut tax: i64 = 0;
    for line in lines {
        let amounts = line.amounts()?;
        subtotal = subtotal
            .checked_add(amounts.subtotal_minor)
            .ok_or_else(too_large)?;
        tax = tax.checked_add(amounts.tax_minor).ok_or_else(too_large)?;
    }
    Ok(InvoiceTotals {
        subtotal_minor: subtotal,
        tax_minor: tax,
        total_minor: subtotal.checked_add(tax).ok_or_else(too_large)?,
    })
}

/// An invoice with its lines in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceWithLines {
    /// The invoice.
    pub invoice: Invoice,
    /// Its lines by position.
    pub lines: Vec<InvoiceLine>,
}

/// A line a person adds. Recurring lines come only from services.
#[derive(Debug, Clone)]
pub struct NewInvoiceLine {
    /// Product, labour or text.
    pub kind: LineKind,
    /// The product; required on a product line, optional on labour.
    pub product_id: Option<Uuid>,
    /// Text; `None` uses the product's name. Required without a product.
    pub description: Option<String>,
    /// Quantity; `None` is one. Not on a text line.
    pub quantity: Option<Quantity>,
    /// Unit price typed on the line; `None` resolves it from the customer's
    /// and the product's prices. Required on labour without a product.
    pub unit_price_minor: Option<i64>,
    /// Tax rate; `None` uses the product's, else the team's default.
    pub tax_rate_id: Option<Uuid>,
    /// The site, on an invoice for the whole customer.
    pub site_id: Option<Uuid>,
    /// Zero-based place among the lines; `None` (or past the end) appends.
    pub index: Option<u16>,
}

/// A change to a draft's header; `None` leaves a field. A monthly draft's
/// issue date and site are what make it the open draft, so only a one-off
/// invoice changes them.
#[derive(Debug, Clone, Default)]
pub struct InvoiceHeaderPatch {
    /// The site; `Some(None)` bills the customer as a whole.
    pub site_id: Option<Option<Uuid>>,
    /// Issue date.
    pub issue_date: Option<NaiveDate>,
    /// Due date, on or after the issue date.
    pub due_date: Option<NaiveDate>,
}

/// A change to a line; `None` leaves a field, and for an optional field
/// `Some(None)` clears it. A cleared price resolves again; changing a
/// recurring line marks it hand-edited.
#[derive(Debug, Clone, Default)]
pub struct LinePatch {
    /// Text.
    pub description: Option<String>,
    /// Quantity.
    pub quantity: Option<Quantity>,
    /// Unit price typed on the line.
    pub unit_price_minor: Option<Option<i64>>,
    /// Tax rate; `Some(None)` uses the product's, else the team's default.
    pub tax_rate_id: Option<Option<Uuid>>,
    /// Site label.
    pub site_id: Option<Option<Uuid>>,
}

/// A line's text: trimmed, not empty, at most 200 characters.
pub(crate) fn line_description(value: Option<String>) -> Result<Option<String>, InvoicingError> {
    optional_short("description", value)
}

/// Where the next page of invoices starts: after this one, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceCursor {
    /// The invoice's issue date.
    pub issue_date: NaiveDate,
    /// The invoice's id.
    pub id: Uuid,
}

/// A page of the team's invoices, newest issue date first.
#[derive(Debug, Clone)]
pub struct InvoiceQuery {
    /// Only this customer's.
    pub customer_id: Option<Uuid>,
    /// Only invoices in this state.
    pub status: Option<InvoiceStatus>,
    /// Only invoices issued on or after this date.
    pub issued_from: Option<NaiveDate>,
    /// Only invoices issued on or before this date.
    pub issued_to: Option<NaiveDate>,
    /// Start after this invoice.
    pub after: Option<InvoiceCursor>,
    /// Page size, 1 to [`super::MAX_PAGE_SIZE`].
    pub limit: u16,
}

impl InvoiceQuery {
    /// The query with its size checked.
    pub fn validated(mut self) -> Result<Self, InvoicingError> {
        self.limit = page_size(self.limit)?;
        Ok(self)
    }
}

/// One page of invoices.
#[derive(Debug, Clone)]
pub struct InvoicePage {
    /// The invoices, newest issue date first.
    pub invoices: Vec<Invoice>,
    /// Where the next page starts; `None` on the last page.
    pub next: Option<InvoiceCursor>,
}

/// What happened to an invoice.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum InvoiceEventKind {
    /// Created, by a person or the drafting job.
    Drafted,
    /// Recurring lines added, refreshed or removed to follow the services.
    RecurringSynced,
    /// A person added a line.
    LineAdded,
    /// A person changed a line.
    LineUpdated,
    /// A person removed a line.
    LineRemoved,
    /// A person reordered the lines.
    LinesReordered,
    /// A person reset a recurring line to its service.
    LineReset,
    /// A person changed the site, issue date or due date.
    HeaderEdited,
    /// A person deleted the draft.
    Deleted,
}

/// One entry in an invoice's audit trail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceEvent {
    /// Id.
    pub id: Uuid,
    /// Owning team.
    pub team_id: Uuid,
    /// The invoice.
    pub invoice_id: Uuid,
    /// The invoice's customer.
    pub customer_id: Uuid,
    /// Who did it; `None` for the drafting job.
    pub actor_user_id: Option<String>,
    /// What happened.
    pub kind: InvoiceEventKind,
    /// The line it concerned.
    pub line_id: Option<Uuid>,
    /// The invoice's version after it.
    pub row_version: i64,
    /// When.
    pub created_at: DateTime<Utc>,
}

impl InvoiceEvent {
    /// An event on `invoice` (at its version after the change).
    pub fn new(
        invoice: &Invoice,
        actor_user_id: Option<String>,
        kind: InvoiceEventKind,
        line_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            id: Uuid::now_v7(),
            team_id: invoice.team_id,
            invoice_id: invoice.id,
            customer_id: invoice.customer_id,
            actor_user_id,
            kind,
            line_id,
            row_version: invoice.row_version,
            created_at: now,
        }
    }
}

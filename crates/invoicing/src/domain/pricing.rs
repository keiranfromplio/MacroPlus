//! Which unit price a line uses.
//!
//! The plan's order is: the price typed on the line, the price set on the
//! customer's recurring service, the customer's own price for the product,
//! then the product's default price.

#[cfg(test)]
mod test;

/// Where a resolved unit price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum PriceSource {
    /// Typed on the line.
    Line,
    /// The price set on the recurring service the line bills.
    RecurringService,
    /// The customer's own price for the product.
    CustomerPrice,
    /// The product's default price.
    ProductDefault,
}

/// The prices that may apply to one line, in minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceLevels {
    /// The price typed on the line.
    pub line: Option<i64>,
    /// The price set on the line's recurring service.
    pub recurring_service: Option<i64>,
    /// The customer's own price for the product.
    pub customer_price: Option<i64>,
    /// The product's default price.
    pub product_default: i64,
}

/// A line's unit price and where it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedPrice {
    /// Unit price before tax, in minor units.
    pub unit_price_minor: i64,
    /// Which level supplied it.
    pub source: PriceSource,
}

/// The first price that exists, in the plan's order.
pub fn resolve_unit_price(levels: PriceLevels) -> ResolvedPrice {
    if let Some(price) = levels.line {
        return ResolvedPrice {
            unit_price_minor: price,
            source: PriceSource::Line,
        };
    }
    if let Some(price) = levels.recurring_service {
        return ResolvedPrice {
            unit_price_minor: price,
            source: PriceSource::RecurringService,
        };
    }
    if let Some(price) = levels.customer_price {
        return ResolvedPrice {
            unit_price_minor: price,
            source: PriceSource::CustomerPrice,
        };
    }
    ResolvedPrice {
        unit_price_minor: levels.product_default,
        source: PriceSource::ProductDefault,
    }
}

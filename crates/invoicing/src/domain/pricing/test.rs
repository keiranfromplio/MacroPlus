use super::*;

#[test]
fn a_typed_line_price_wins_over_every_other_level() {
    let resolved = resolve_unit_price(PriceLevels {
        line: Some(0),
        recurring_service: Some(4_000),
        customer_price: Some(4_500),
        product_default: 5_000,
    });
    assert_eq!(
        resolved,
        ResolvedPrice {
            unit_price_minor: 0,
            source: PriceSource::Line,
        }
    );
}

#[test]
fn the_customer_price_wins_over_the_product_default() {
    let resolved = resolve_unit_price(PriceLevels {
        line: None,
        recurring_service: None,
        customer_price: Some(4_500),
        product_default: 5_000,
    });
    assert_eq!(
        resolved,
        ResolvedPrice {
            unit_price_minor: 4_500,
            source: PriceSource::CustomerPrice,
        }
    );
}

#[test]
fn the_product_default_applies_when_nothing_else_is_set() {
    let resolved = resolve_unit_price(PriceLevels {
        line: None,
        recurring_service: None,
        customer_price: None,
        product_default: 5_000,
    });
    assert_eq!(
        resolved,
        ResolvedPrice {
            unit_price_minor: 5_000,
            source: PriceSource::ProductDefault,
        }
    );
}

#[test]
fn the_recurring_service_price_wins_over_the_customer_price() {
    let resolved = resolve_unit_price(PriceLevels {
        line: None,
        recurring_service: Some(4_000),
        customer_price: Some(4_500),
        product_default: 5_000,
    });
    assert_eq!(
        resolved,
        ResolvedPrice {
            unit_price_minor: 4_000,
            source: PriceSource::RecurringService,
        }
    );
}

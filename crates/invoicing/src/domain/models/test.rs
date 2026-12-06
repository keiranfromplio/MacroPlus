use chrono::{TimeZone, Utc};

use super::*;

const TEAM: Uuid = Uuid::from_u128(1);

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).single().unwrap()
}

#[test]
fn invoicing_turns_on_only_with_a_currency_and_a_time_zone() {
    let defaults = InvoicingSettings::defaults(TEAM);
    assert!(matches!(
        defaults.clone().apply(SettingsPatch {
            enabled: Some(true),
            ..SettingsPatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));

    let settings = defaults
        .apply(SettingsPatch {
            enabled: Some(true),
            currency: Some(Some("gbp".into())),
            time_zone: Some(Some("Europe/London".into())),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert!(settings.enabled);
    assert_eq!(
        settings.currency.as_ref().map(CurrencyCode::as_str),
        Some("GBP")
    );
    assert_eq!(settings.time_zone, Some(chrono_tz::Europe::London));

    // Clearing the currency while on is refused.
    assert!(matches!(
        settings.apply(SettingsPatch {
            currency: Some(None),
            ..SettingsPatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));
}

#[test]
fn settings_reject_values_outside_their_range() {
    for patch in [
        SettingsPatch {
            due_day: Some(29),
            ..SettingsPatch::default()
        },
        SettingsPatch {
            due_day: Some(0),
            ..SettingsPatch::default()
        },
        SettingsPatch {
            currency: Some(Some("POUND".into())),
            ..SettingsPatch::default()
        },
        SettingsPatch {
            time_zone: Some(Some("Mars/Olympus".into())),
            ..SettingsPatch::default()
        },
        SettingsPatch {
            next_number: Some(0),
            ..SettingsPatch::default()
        },
        SettingsPatch {
            reply_to: Some(Some("not an address".into())),
            ..SettingsPatch::default()
        },
        SettingsPatch {
            sender_email: Some(Some("not an address".into())),
            ..SettingsPatch::default()
        },
    ] {
        assert!(
            matches!(
                InvoicingSettings::defaults(TEAM).apply(patch.clone()),
                Err(InvoicingError::Invalid(_))
            ),
            "{patch:?}"
        );
    }
}

#[test]
fn a_settings_patch_leaves_fields_it_does_not_name() {
    let settings = InvoicingSettings::defaults(TEAM)
        .apply(SettingsPatch {
            sender_name: Some(Some("Accounts".into())),
            number_prefix: Some("ACME-".into()),
            ..SettingsPatch::default()
        })
        .unwrap()
        .apply(SettingsPatch {
            due_day: Some(1),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(settings.sender_name.as_deref(), Some("Accounts"));
    assert_eq!(settings.number_prefix, "ACME-");
    assert_eq!(settings.due_day.get(), 1);
    assert_eq!(settings.next_number, 1);
}

fn product() -> Product {
    NewProduct {
        kind: ProductKind::Physical,
        sku: Some(" RTR-1 ".into()),
        name: " Router ".into(),
        unit: Some("each".into()),
        default_price_minor: 12_999,
        cost_minor: Some(8_000),
        tax_rate_id: None,
        default_interval_months: None,
        default_bill_in_advance: false,
        stock_tracked: true,
        serialised: true,
        xero_account_code: None,
        xero_item_code: None,
    }
    .into_product(TEAM, now())
    .unwrap()
}

#[test]
fn a_new_product_is_trimmed_and_owned_by_the_team() {
    let product = product();
    assert_eq!(product.team_id, TEAM);
    assert_eq!(product.name, "Router");
    assert_eq!(product.sku.as_deref(), Some("RTR-1"));
    assert_eq!(product.archived_at, None);
}

#[test]
fn only_physical_stock_tracked_products_are_serialised() {
    assert!(matches!(
        product().apply(ProductPatch {
            stock_tracked: Some(false),
            ..ProductPatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));
    assert!(matches!(
        product().apply(ProductPatch {
            kind: Some(ProductKind::Service),
            ..ProductPatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));
    let plain = product()
        .apply(ProductPatch {
            kind: Some(ProductKind::Service),
            stock_tracked: Some(false),
            serialised: Some(false),
            default_interval_months: Some(Some(3)),
            ..ProductPatch::default()
        })
        .unwrap();
    assert_eq!(plain.default_interval_months, Some(3));
}

#[test]
fn a_recurring_interval_is_monthly_quarterly_or_annual() {
    assert!(matches!(
        product().apply(ProductPatch {
            default_interval_months: Some(Some(6)),
            ..ProductPatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));
}

#[test]
fn a_tax_rate_is_at_most_one_hundred_percent() {
    let rate = NewTaxRate {
        name: "Standard".into(),
        rate_basis_points: 2000,
        xero_tax_type: Some("OUTPUT2".into()),
    }
    .into_tax_rate(TEAM, now())
    .unwrap();
    assert_eq!(rate.rate_basis_points, 2000);
    assert!(matches!(
        rate.apply(TaxRatePatch {
            rate_basis_points: Some(10_001),
            ..TaxRatePatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));
}

#[test]
fn billing_emails_are_normalised_and_checked() {
    let customer = NewCustomer {
        billing_email_to: vec![
            "Accounts@Example.com".into(),
            "accounts@example.com".into(),
            " ".into(),
        ],
        billing_email_cc: vec!["owner@example.com".into()],
        due_day: Some(5),
        ..NewCustomer::default()
    }
    .into_customer(TEAM, Uuid::from_u128(2), now())
    .unwrap();
    assert_eq!(customer.billing_email_to, vec!["accounts@example.com"]);
    assert_eq!(customer.due_day.map(DueDay::get), Some(5));

    assert!(matches!(
        customer.apply(CustomerPatch {
            billing_email_cc: Some(vec!["nobody".into()]),
            ..CustomerPatch::default()
        }),
        Err(InvoicingError::Invalid(_))
    ));
}

#[test]
fn a_site_with_an_empty_email_list_falls_back_to_the_customer() {
    let site = NewCustomerSite {
        name: "Head office".into(),
        address: None,
        billing_email_to: Some(vec![]),
        billing_email_cc: Some(vec!["site@example.com".into()]),
    }
    .into_site(TEAM, Uuid::from_u128(3), now())
    .unwrap();
    assert_eq!(site.billing_email_to, None);
    assert_eq!(
        site.billing_email_cc,
        Some(vec!["site@example.com".to_owned()])
    );
}

#[test]
fn member_access_counts_admins_whatever_their_switch() {
    let admin = MemberAccess {
        user_id: "macro|admin@example.com".into(),
        is_admin: true,
        invoicing_access: false,
    };
    assert!(admin.has_access());
    let member = MemberAccess {
        user_id: "macro|member@example.com".into(),
        is_admin: false,
        invoicing_access: false,
    };
    assert!(!member.has_access());
}

fn charge(unit_price_minor: i64, thousandths: i64, tax_basis_points: Option<u16>) -> LineCharge {
    LineCharge {
        quantity: Quantity::from_thousandths(thousandths).unwrap(),
        unit_price_minor,
        tax_rate_id: None,
        tax_basis_points,
    }
}

#[test]
fn line_amounts_round_half_away_from_zero_as_the_web_does() {
    // The same cases as `lineAmounts` in the web's `core/invoices.test.ts`.
    // 19.99 x 1.5 = 29.985
    assert_eq!(
        charge(1999, 1500, None).amounts().unwrap(),
        LineAmounts {
            subtotal_minor: 2999,
            tax_minor: 0
        }
    );
    // -19.99 x 1.5 rounds away from zero too.
    assert_eq!(
        charge(-1999, 1500, None).amounts().unwrap().subtotal_minor,
        -2999
    );
    assert_eq!(
        charge(123_456_789_012, 3333, None)
            .amounts()
            .unwrap()
            .subtotal_minor,
        411_481_477_777
    );
}

#[test]
fn invoice_tax_is_rounded_per_line_then_summed() {
    // Three lines of 3.33 at 20%: each carries 0.67, so tax is 2.01, not the
    // 2.00 of rounding the 9.99 subtotal once (web `invoiceTotals`).
    let amounts: Vec<LineAmounts> = (0..3)
        .map(|_| charge(333, 1000, Some(2000)).amounts().unwrap())
        .collect();
    assert!(amounts.iter().all(|line| line.tax_minor == 67));
    assert_eq!(
        amounts.iter().map(|line| line.subtotal_minor).sum::<i64>(),
        999
    );
    assert_eq!(amounts.iter().map(|line| line.tax_minor).sum::<i64>(), 201);

    // 19.99 x 3 at 5% = 299.85 tax, rounded to 300.
    assert_eq!(
        charge(1999, 3000, Some(500)).amounts().unwrap().tax_minor,
        300
    );
}

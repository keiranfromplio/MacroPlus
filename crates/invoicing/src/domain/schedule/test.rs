use chrono::NaiveDate;

use super::{BillingPeriod, ServiceSchedule, first_of_next_month};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn schedule(start: NaiveDate, months: u32, advance: bool) -> ServiceSchedule {
    ServiceSchedule {
        start_date: start,
        end_date: None,
        interval_months: months,
        bill_in_advance: advance,
    }
}

fn period(start: NaiveDate, end: NaiveDate) -> Option<BillingPeriod> {
    Some(BillingPeriod { start, end })
}

#[test]
fn monthly_in_arrears_bills_the_month_just_ended() {
    let service = schedule(date(2026, 1, 1), 1, false);
    // Nothing on the start month itself: January is not over.
    assert_eq!(service.period_due_on(date(2026, 1, 1)), None);
    assert_eq!(
        service.period_due_on(date(2026, 2, 1)),
        period(date(2026, 1, 1), date(2026, 2, 1))
    );
    assert_eq!(
        service.period_due_on(date(2026, 3, 1)),
        period(date(2026, 2, 1), date(2026, 3, 1))
    );
    assert_eq!(
        service.period_due_on(date(2026, 3, 1)).unwrap().last_day(),
        date(2026, 2, 28)
    );
    // Before the service exists.
    assert_eq!(service.period_due_on(date(2025, 12, 1)), None);
}

#[test]
fn only_the_first_of_a_month_is_an_invoice_date() {
    let service = schedule(date(2026, 1, 1), 1, false);
    assert_eq!(service.period_due_on(date(2026, 2, 2)), None);
    assert_eq!(service.period_due_on(date(2026, 2, 28)), None);
}

#[test]
fn monthly_in_advance_bills_the_month_about_to_start() {
    let service = schedule(date(2026, 1, 1), 1, true);
    assert_eq!(
        service.period_due_on(date(2026, 1, 1)),
        period(date(2026, 1, 1), date(2026, 2, 1))
    );
    assert_eq!(
        service.period_due_on(date(2026, 2, 1)),
        period(date(2026, 2, 1), date(2026, 3, 1))
    );
    assert_eq!(service.period_due_on(date(2025, 12, 1)), None);
}

#[test]
fn a_mid_month_start_counts_from_the_next_first() {
    let arrears = schedule(date(2026, 1, 15), 1, false);
    assert_eq!(arrears.anchor(), Some(date(2026, 2, 1)));
    // The part of January is a manual line, so 1 February bills nothing.
    assert_eq!(arrears.period_due_on(date(2026, 2, 1)), None);
    assert_eq!(
        arrears.period_due_on(date(2026, 3, 1)),
        period(date(2026, 2, 1), date(2026, 3, 1))
    );

    let advance = schedule(date(2026, 1, 15), 1, true);
    assert_eq!(advance.period_due_on(date(2026, 1, 1)), None);
    assert_eq!(
        advance.period_due_on(date(2026, 2, 1)),
        period(date(2026, 2, 1), date(2026, 3, 1))
    );

    // The last day of a month counts from the next 1st too.
    let late = schedule(date(2026, 1, 31), 1, false);
    assert_eq!(late.anchor(), Some(date(2026, 2, 1)));
}

#[test]
fn quarterly_bills_every_third_month_from_the_anchor() {
    let arrears = schedule(date(2026, 2, 1), 3, false);
    for (month, due) in [
        (2, false),
        (3, false),
        (4, false),
        (5, true),
        (6, false),
        (7, false),
        (8, true),
    ] {
        assert_eq!(
            arrears.period_due_on(date(2026, month, 1)).is_some(),
            due,
            "month {month}"
        );
    }
    assert_eq!(
        arrears.period_due_on(date(2026, 5, 1)),
        period(date(2026, 2, 1), date(2026, 5, 1))
    );

    let advance = schedule(date(2026, 2, 1), 3, true);
    assert_eq!(
        advance.period_due_on(date(2026, 2, 1)),
        period(date(2026, 2, 1), date(2026, 5, 1))
    );
    assert_eq!(advance.period_due_on(date(2026, 3, 1)), None);
    assert_eq!(
        advance.period_due_on(date(2026, 5, 1)),
        period(date(2026, 5, 1), date(2026, 8, 1))
    );
}

#[test]
fn quarterly_periods_cross_the_year_boundary() {
    let service = schedule(date(2026, 11, 1), 3, false);
    assert_eq!(
        service.period_due_on(date(2027, 2, 1)),
        period(date(2026, 11, 1), date(2027, 2, 1))
    );
    let advance = schedule(date(2026, 11, 1), 3, true);
    assert_eq!(
        advance.period_due_on(date(2027, 2, 1)),
        period(date(2027, 2, 1), date(2027, 5, 1))
    );
}

#[test]
fn monthly_in_arrears_crosses_the_year_boundary() {
    let service = schedule(date(2026, 12, 1), 1, false);
    assert_eq!(
        service.period_due_on(date(2027, 1, 1)),
        period(date(2026, 12, 1), date(2027, 1, 1))
    );
    assert_eq!(
        service.period_due_on(date(2027, 1, 1)).unwrap().last_day(),
        date(2026, 12, 31)
    );
}

#[test]
fn annual_bills_once_a_year() {
    let arrears = schedule(date(2026, 3, 10), 12, false);
    assert_eq!(arrears.anchor(), Some(date(2026, 4, 1)));
    assert_eq!(arrears.period_due_on(date(2026, 4, 1)), None);
    assert_eq!(arrears.period_due_on(date(2027, 3, 1)), None);
    assert_eq!(
        arrears.period_due_on(date(2027, 4, 1)),
        period(date(2026, 4, 1), date(2027, 4, 1))
    );
    assert_eq!(arrears.period_due_on(date(2027, 5, 1)), None);
    assert_eq!(
        arrears.period_due_on(date(2028, 4, 1)),
        period(date(2027, 4, 1), date(2028, 4, 1))
    );

    let advance = schedule(date(2026, 1, 1), 12, true);
    assert_eq!(
        advance.period_due_on(date(2026, 1, 1)),
        period(date(2026, 1, 1), date(2027, 1, 1))
    );
    assert_eq!(advance.period_due_on(date(2026, 7, 1)), None);
    assert_eq!(
        advance.period_due_on(date(2027, 1, 1)),
        period(date(2027, 1, 1), date(2028, 1, 1))
    );
}

#[test]
fn a_leap_year_february_is_one_month() {
    let service = schedule(date(2028, 2, 1), 1, false);
    let february = service.period_due_on(date(2028, 3, 1)).unwrap();
    assert_eq!(february.last_day(), date(2028, 2, 29));
}

#[test]
fn an_ended_service_bills_its_final_period_then_drops_off() {
    let mut service = schedule(date(2026, 1, 1), 1, false);
    service.end_date = Some(date(2026, 3, 20));
    // March bills on 1 April, its period cut at the end date.
    assert_eq!(
        service.period_due_on(date(2026, 4, 1)),
        period(date(2026, 3, 1), date(2026, 3, 21))
    );
    assert_eq!(service.period_due_on(date(2026, 5, 1)), None);
    assert_eq!(service.last_invoice_date(), Some(date(2026, 4, 1)));
    assert!(service.bills_on_or_after(date(2026, 4, 1)));
    assert!(!service.bills_on_or_after(date(2026, 5, 1)));

    // Ending on the last day of a month bills that month and no more.
    service.end_date = Some(date(2026, 3, 31));
    assert!(service.period_due_on(date(2026, 4, 1)).is_some());
    assert_eq!(service.period_due_on(date(2026, 5, 1)), None);

    // Ending on the 1st still bills the period starting that day.
    service.end_date = Some(date(2026, 3, 1));
    assert!(service.period_due_on(date(2026, 4, 1)).is_some());
    assert_eq!(service.last_invoice_date(), Some(date(2026, 4, 1)));
}

#[test]
fn an_ended_advance_service_stops_after_its_last_period_starts() {
    let mut service = schedule(date(2026, 1, 1), 1, true);
    service.end_date = Some(date(2026, 3, 20));
    assert!(service.period_due_on(date(2026, 3, 1)).is_some());
    assert_eq!(service.period_due_on(date(2026, 4, 1)), None);
    assert_eq!(service.last_invoice_date(), Some(date(2026, 3, 1)));
}

#[test]
fn an_ended_quarterly_service_bills_its_last_quarter_on_the_next_first() {
    let mut service = schedule(date(2026, 1, 1), 3, false);
    service.end_date = Some(date(2026, 5, 10));
    assert!(service.period_due_on(date(2026, 4, 1)).is_some());
    // Not at quarter end (1 July): on the 1st after the end date, cut there.
    assert_eq!(
        service.period_due_on(date(2026, 6, 1)),
        period(date(2026, 4, 1), date(2026, 5, 11))
    );
    assert_eq!(service.period_due_on(date(2026, 7, 1)), None);
    assert_eq!(service.last_invoice_date(), Some(date(2026, 6, 1)));
    assert!(!service.bills_on_or_after(date(2026, 7, 1)));

    // Ending in the first quarter, before any regular date.
    service.end_date = Some(date(2026, 2, 15));
    assert_eq!(
        service.period_due_on(date(2026, 3, 1)),
        period(date(2026, 1, 1), date(2026, 2, 16))
    );
    assert_eq!(service.period_due_on(date(2026, 4, 1)), None);

    // Ending on a quarter's last day is the regular date.
    service.end_date = Some(date(2026, 6, 30));
    assert_eq!(
        service.period_due_on(date(2026, 7, 1)),
        period(date(2026, 4, 1), date(2026, 7, 1))
    );
}

#[test]
fn an_ended_annual_service_in_advance_bills_no_period_after_its_end() {
    let mut service = schedule(date(2026, 1, 1), 12, true);
    service.end_date = Some(date(2027, 3, 31));
    assert!(service.period_due_on(date(2027, 1, 1)).is_some());
    assert_eq!(service.period_due_on(date(2028, 1, 1)), None);
    assert_eq!(service.last_invoice_date(), Some(date(2027, 1, 1)));
}

#[test]
fn a_service_ending_before_its_first_full_period_never_bills() {
    let mut service = schedule(date(2026, 1, 10), 1, false);
    service.end_date = Some(date(2026, 1, 25));
    for month in 1..=4 {
        assert_eq!(service.period_due_on(date(2026, month, 1)), None);
    }
    assert_eq!(service.last_invoice_date(), None);
    assert!(!service.bills_on_or_after(date(2026, 2, 1)));
}

#[test]
fn an_open_ended_service_always_may_bill() {
    let service = schedule(date(2026, 1, 1), 12, false);
    assert_eq!(service.last_invoice_date(), None);
    assert!(service.bills_on_or_after(date(2040, 1, 1)));
}

#[test]
fn the_next_first_crosses_month_and_year_ends() {
    assert_eq!(
        first_of_next_month(date(2026, 1, 31)),
        Some(date(2026, 2, 1))
    );
    assert_eq!(
        first_of_next_month(date(2026, 12, 1)),
        Some(date(2027, 1, 1))
    );
    assert_eq!(
        first_of_next_month(date(2026, 12, 31)),
        Some(date(2027, 1, 1))
    );
}

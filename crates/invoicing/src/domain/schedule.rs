//! When a recurring service bills: a pure function of its dates, so nothing
//! is stored as "next run" and nothing can drift or be advanced twice.
//!
//! Invoices are dated the 1st of a month. A service counts from its anchor:
//! its start date when that is a 1st, otherwise the 1st of the next month
//! (the part-month before is a manual line). It is due on an invoice date a
//! whole number of intervals after its anchor.
//!
//! - In arrears (the default) the line covers the interval that just ended,
//!   so the first line is one interval after the anchor.
//! - In advance the line covers the interval about to start, so the first
//!   line is on the anchor itself.
//!
//! A service with an end date bills no period that starts after it. In
//! advance, its last line is on the last period start on or before the end
//! date. In arrears, the period it ends in bills on the 1st after the end
//! date, even when that is before the period's own end (a quarter ended in
//! its second month bills on the next 1st), then the service drops off.

use chrono::{Datelike, Months, NaiveDate};

#[cfg(test)]
mod test;

/// The dates a recurring service bills on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceSchedule {
    /// First day of service.
    pub start_date: NaiveDate,
    /// Last day of service.
    pub end_date: Option<NaiveDate>,
    /// 1, 3 or 12.
    pub interval_months: u32,
    /// Bill the period about to start instead of the one just ended.
    pub bill_in_advance: bool,
}

/// The period one line bills: from `start` up to, not including, `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BillingPeriod {
    /// First day.
    pub start: NaiveDate,
    /// The day after the last.
    pub end: NaiveDate,
}

impl BillingPeriod {
    /// The last day billed.
    pub fn last_day(&self) -> NaiveDate {
        self.end.pred_opt().unwrap_or(self.end)
    }
}

/// The 1st of `date`'s month.
pub fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

/// The 1st of the month after `date`'s.
pub fn first_of_next_month(date: NaiveDate) -> Option<NaiveDate> {
    first_of_month(date).checked_add_months(Months::new(1))
}

/// Whole months from the 1st of `from`'s month to the 1st of `to`'s;
/// negative when `to` is earlier.
fn months_between(from: NaiveDate, to: NaiveDate) -> i64 {
    let years = i64::from(to.year()) - i64::from(from.year());
    years * 12 + i64::from(to.month()) - i64::from(from.month())
}

impl ServiceSchedule {
    /// The 1st the service counts from: its start when that is a 1st,
    /// otherwise the 1st of the next month.
    pub fn anchor(&self) -> Option<NaiveDate> {
        if self.start_date.day() == 1 {
            Some(self.start_date)
        } else {
            first_of_next_month(self.start_date)
        }
    }

    /// The period the service bills on the invoice dated `invoice_date`, if
    /// any. Only a 1st of the month is an invoice date.
    pub fn period_due_on(&self, invoice_date: NaiveDate) -> Option<BillingPeriod> {
        if invoice_date.day() != 1 || self.interval_months == 0 {
            return None;
        }
        let anchor = self.anchor()?;
        if !self.bill_in_advance
            && let Some(end_date) = self.end_date
        {
            let final_date = first_of_next_month(end_date)?;
            if invoice_date > final_date {
                return None;
            }
            if invoice_date == final_date {
                // The period the service ends in, cut at its end date.
                let start = self.last_period_start()?;
                let full_end = start.checked_add_months(Months::new(self.interval_months))?;
                let end = full_end.min(end_date.succ_opt()?);
                return Some(BillingPeriod { start, end });
            }
        }
        let interval = i64::from(self.interval_months);
        let elapsed = months_between(anchor, invoice_date);
        let first_due = if self.bill_in_advance { 0 } else { interval };
        if elapsed < first_due || elapsed % interval != 0 {
            return None;
        }

        let start = if self.bill_in_advance {
            invoice_date
        } else {
            invoice_date.checked_sub_months(Months::new(self.interval_months))?
        };
        if self.end_date.is_some_and(|end| start > end) {
            return None;
        }
        let end = start.checked_add_months(Months::new(self.interval_months))?;
        Some(BillingPeriod { start, end })
    }

    /// The start of the last period on or before the end date; `None`
    /// while it has no end date, or when it ends before its anchor.
    fn last_period_start(&self) -> Option<NaiveDate> {
        let end = self.end_date?;
        let anchor = self.anchor()?;
        if end < anchor || self.interval_months == 0 {
            return None;
        }
        let elapsed = months_between(anchor, end);
        let periods = elapsed / i64::from(self.interval_months);
        let offset = u32::try_from(periods).ok()? * self.interval_months;
        anchor.checked_add_months(Months::new(offset))
    }

    /// The last invoice date the service bills on; `None` while it has no
    /// end date, or when it ends before its anchor.
    pub fn last_invoice_date(&self) -> Option<NaiveDate> {
        let last_start = self.last_period_start()?;
        if self.bill_in_advance {
            Some(last_start)
        } else {
            first_of_next_month(self.end_date?)
        }
    }

    /// Whether the service may still bill on or after `invoice_date`.
    pub fn bills_on_or_after(&self, invoice_date: NaiveDate) -> bool {
        match self.end_date {
            None => true,
            Some(_) => self
                .last_invoice_date()
                .is_some_and(|last| last >= invoice_date),
        }
    }
}

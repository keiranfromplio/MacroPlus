//! Drafting a month ahead: which open drafts a customer has and which
//! recurring lines they hold. Pure: storage hands in what it holds and gets
//! back the drafts to write.
//!
//! The open monthly draft is the one dated the 1st of next month in the
//! team's time zone. It holds one line per recurring service due on that
//! date ([`crate::domain::schedule`]), unless that service's period is on
//! another invoice already. A line follows its service until a person edits
//! it; an edited line stays as the person left it.

use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::{
    models::{
        CurrencyCode, Customer, DueDay, Invoice, InvoiceLine, InvoiceStatus, InvoiceTotals,
        InvoicingError, LineCharge, LineKind, LinePeriod, Product, RecurringService,
        RecurringStatus, invoice_totals,
    },
    pricing::{PriceLevels, resolve_unit_price},
    schedule::{BillingPeriod, first_of_next_month},
};

#[cfg(test)]
mod test;

/// The issue date of the open monthly draft at `now` in `time_zone`: the
/// 1st of next month, so the draft dated the 1st of a month exists from the
/// 1st of the month before.
pub fn open_issue_date(now: DateTime<Utc>, time_zone: Tz) -> Result<NaiveDate, InvoicingError> {
    let today = now.with_timezone(&time_zone).date_naive();
    first_of_next_month(today)
        .ok_or_else(|| InvoicingError::Invalid("the issue date is out of range".into()))
}

/// The due date of an invoice issued on `issue_date`: `due_day` of the issue
/// month, or of the next month when that day is before the issue date.
pub fn due_date(issue_date: NaiveDate, due_day: DueDay) -> Result<NaiveDate, InvoicingError> {
    let out_of_range = || InvoicingError::Invalid("the due date is out of range".into());
    let in_month = issue_date
        .with_day(u32::from(due_day.get()))
        .ok_or_else(out_of_range)?;
    if in_month >= issue_date {
        return Ok(in_month);
    }
    first_of_next_month(issue_date)
        .and_then(|next| next.with_day(u32::from(due_day.get())))
        .ok_or_else(out_of_range)
}

/// What a line's price and tax resolve from: the products involved, the
/// customer's own prices and the team's tax rates.
#[derive(Debug, Clone, Default)]
pub struct LinePricing {
    /// Products by id.
    pub products: HashMap<Uuid, Product>,
    /// The customer's own prices by product id.
    pub customer_prices: HashMap<Uuid, i64>,
    /// Tax rates' basis points by id.
    pub tax_rates: HashMap<Uuid, u16>,
    /// The team's default tax rate.
    pub default_tax_rate_id: Option<Uuid>,
}

impl LinePricing {
    /// A product, or not found.
    pub fn product(&self, id: Uuid) -> Result<&Product, InvoicingError> {
        self.products
            .get(&id)
            .ok_or(InvoicingError::NotFound("product"))
    }

    /// The rate a line uses: the one chosen, else the product's, else the
    /// team's default; with its basis points.
    pub fn tax(
        &self,
        chosen: Option<Uuid>,
        product: Option<&Product>,
    ) -> Result<(Option<Uuid>, Option<u16>), InvoicingError> {
        let rate_id = chosen
            .or_else(|| product.and_then(|product| product.tax_rate_id))
            .or(self.default_tax_rate_id);
        let Some(rate_id) = rate_id else {
            return Ok((None, None));
        };
        let basis_points = self
            .tax_rates
            .get(&rate_id)
            .copied()
            .ok_or(InvoicingError::NotFound("tax rate"))?;
        Ok((Some(rate_id), Some(basis_points)))
    }

    /// The unit price of a line for `product`, with the price typed on the
    /// line and the recurring service's price when there are any.
    pub fn unit_price(
        &self,
        product: &Product,
        line: Option<i64>,
        recurring_service: Option<i64>,
    ) -> i64 {
        resolve_unit_price(PriceLevels {
            line,
            recurring_service,
            customer_price: self.customer_prices.get(&product.id).copied(),
            product_default: product.default_price_minor,
        })
        .unit_price_minor
    }

    /// A recurring line's content as its service sets it, keeping the line's
    /// identity and place.
    pub fn follow_service(
        &self,
        mut line: InvoiceLine,
        service: &RecurringService,
        period: BillingPeriod,
    ) -> Result<InvoiceLine, InvoicingError> {
        let product = self.product(service.product_id)?;
        let (tax_rate_id, tax_basis_points) = self.tax(None, Some(product))?;
        line.kind = LineKind::Recurring;
        line.site_id = service.site_id;
        line.recurring_service_id = Some(service.id);
        line.period = Some(LinePeriod {
            start: period.start,
            end: period.last_day(),
        });
        line.product_id = Some(product.id);
        line.description = service
            .description
            .clone()
            .unwrap_or_else(|| product.name.clone());
        line.charge = Some(LineCharge {
            quantity: service.quantity,
            unit_price_minor: self.unit_price(product, None, service.price_override_minor),
            tax_rate_id,
            tax_basis_points,
        });
        line.hand_edited = false;
        Ok(line)
    }
}

/// What drafting a customer for one issue date works from.
#[derive(Debug)]
pub struct DraftingContext<'a> {
    /// The customer, locked.
    pub customer: &'a Customer,
    /// The open drafts' issue date.
    pub issue_date: NaiveDate,
    /// A new draft's due date.
    pub due_date: NaiveDate,
    /// A new draft's currency.
    pub currency: &'a CurrencyCode,
    /// The customer's recurring services.
    pub services: &'a [RecurringService],
    /// Prices and tax for their lines.
    pub pricing: &'a LinePricing,
    /// Service periods on invoices other than the open drafts.
    pub billed_elsewhere: &'a HashSet<(Uuid, NaiveDate)>,
    /// A service being deleted: its lines leave the drafts, edited or not.
    pub removed_service: Option<Uuid>,
    /// Drafts (by site, or none) to make even without a recurring service.
    pub required_sites: &'a [Option<Uuid>],
    /// The time of the change.
    pub now: DateTime<Utc>,
}

/// A draft to write: new (`previous_version` is `None`) or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftChange {
    /// The draft as it is to be stored.
    pub invoice: Invoice,
    /// The stored version it changes; `None` for a new draft.
    pub previous_version: Option<i64>,
    /// Its stored lines.
    pub before: Vec<InvoiceLine>,
    /// Its lines after the change.
    pub after: Vec<InvoiceLine>,
}

impl DraftChange {
    /// The draft's lines added, changed or removed, for spans.
    pub fn lines_changed(&self) -> usize {
        let added_or_changed = self
            .after
            .iter()
            .filter(|line| !self.before.contains(line))
            .count();
        let removed = self
            .before
            .iter()
            .filter(|line| !self.after.iter().any(|after| after.id == line.id))
            .count();
        added_or_changed + removed
    }
}

/// One draft being worked on.
struct Working {
    invoice: Option<Invoice>,
    before: Vec<InvoiceLine>,
    lines: Vec<InvoiceLine>,
    id: Uuid,
}

impl Working {
    fn next_position(&self) -> i32 {
        self.lines
            .iter()
            .map(|line| line.position)
            .max()
            .map_or(0, |max| max.saturating_add(1))
    }
}

/// The open drafts of `context.customer` for its issue date, given the
/// stored `drafts` with their lines: which to create and which change.
/// Drafts left as they were are not returned.
pub fn plan_drafts(
    context: &DraftingContext<'_>,
    drafts: Vec<(Invoice, Vec<InvoiceLine>)>,
) -> Result<Vec<DraftChange>, InvoicingError> {
    let customer = context.customer;
    let site_of = |service: &RecurringService| {
        if customer.invoice_per_site {
            service.site_id
        } else {
            None
        }
    };

    // Services that may still bill on this draft or later.
    let live: Vec<&RecurringService> = context
        .services
        .iter()
        .filter(|service| service.status == RecurringStatus::Active)
        .filter(|service| Some(service.id) != context.removed_service)
        .filter(|service| service.schedule().bills_on_or_after(context.issue_date))
        .collect();

    // The lines due on this date, by service and period start.
    let mut due: HashMap<(Uuid, NaiveDate), (&RecurringService, BillingPeriod)> = HashMap::new();
    for service in &live {
        let Some(period) = service.schedule().period_due_on(context.issue_date) else {
            continue;
        };
        if context
            .billed_elsewhere
            .contains(&(service.id, period.start))
        {
            continue;
        }
        due.insert((service.id, period.start), (service, period));
    }

    // One draft per site key: the stored ones, every live service's, and
    // the ones asked for.
    let mut sites: BTreeSet<Option<Uuid>> = live.iter().map(|service| site_of(service)).collect();
    sites.extend(context.required_sites.iter().copied());
    let mut working: Vec<(Option<Uuid>, Working)> = Vec::new();
    for (invoice, lines) in drafts {
        sites.remove(&invoice.site_id);
        working.push((
            invoice.site_id,
            Working {
                id: invoice.id,
                before: lines.clone(),
                lines,
                invoice: Some(invoice),
            },
        ));
    }
    for site in sites {
        working.push((
            site,
            Working {
                invoice: None,
                before: Vec::new(),
                lines: Vec::new(),
                id: Uuid::now_v7(),
            },
        ));
    }
    working.sort_by_key(|(site, _)| *site);

    // Reconcile the recurring lines already on the drafts.
    let mut satisfied: HashSet<(Uuid, NaiveDate)> = HashSet::new();
    let mut moving: Vec<InvoiceLine> = Vec::new();
    for (site, draft) in &mut working {
        let mut kept = Vec::with_capacity(draft.lines.len());
        for line in std::mem::take(&mut draft.lines) {
            let (Some(service_id), Some(period)) = (line.recurring_service_id, line.period) else {
                kept.push(line);
                continue;
            };
            if Some(service_id) == context.removed_service {
                continue;
            }
            let key = (service_id, period.start);
            match due.get(&key) {
                Some(_) if line.hand_edited => {
                    satisfied.insert(key);
                    kept.push(line);
                }
                Some((service, billing)) => {
                    satisfied.insert(key);
                    let line = context.pricing.follow_service(line, service, *billing)?;
                    if site_of(service) == *site {
                        kept.push(line);
                    } else {
                        moving.push(line);
                    }
                }
                None if line.hand_edited => kept.push(line),
                None => {}
            }
        }
        draft.lines = kept;
    }

    // Lines whose service moved site go to the new site's draft, last.
    for mut line in moving {
        let Some(service) = line
            .recurring_service_id
            .and_then(|id| live.iter().find(|service| service.id == id))
        else {
            continue;
        };
        let site = site_of(service);
        if let Some((_, draft)) = working.iter_mut().find(|(key, _)| *key == site) {
            line.invoice_id = draft.id;
            line.position = draft.next_position();
            draft.lines.push(line);
        }
    }

    // New lines for what is due and on no invoice, in service order.
    for service in &live {
        let Some(period) = service.schedule().period_due_on(context.issue_date) else {
            continue;
        };
        let key = (service.id, period.start);
        if !due.contains_key(&key) || satisfied.contains(&key) {
            continue;
        }
        let site = site_of(service);
        let Some((_, draft)) = working.iter_mut().find(|(key, _)| *key == site) else {
            continue;
        };
        let blank = InvoiceLine {
            id: Uuid::now_v7(),
            team_id: customer.team_id,
            invoice_id: draft.id,
            position: draft.next_position(),
            kind: LineKind::Recurring,
            site_id: None,
            recurring_service_id: None,
            period: None,
            product_id: None,
            description: String::new(),
            charge: None,
            hand_edited: false,
            task_id: None,
        };
        let line = context.pricing.follow_service(blank, service, period)?;
        draft.lines.push(line);
    }

    let mut changes = Vec::new();
    for (site, draft) in working {
        let totals = invoice_totals(&draft.lines)?;
        match draft.invoice {
            Some(invoice) => {
                if draft.lines == draft.before {
                    continue;
                }
                let previous_version = invoice.row_version;
                changes.push(DraftChange {
                    invoice: Invoice {
                        totals,
                        row_version: previous_version + 1,
                        updated_at: context.now,
                        ..invoice
                    },
                    previous_version: Some(previous_version),
                    before: draft.before,
                    after: draft.lines,
                });
            }
            None => changes.push(DraftChange {
                invoice: new_draft(context, draft.id, site, totals),
                previous_version: None,
                before: Vec::new(),
                after: draft.lines,
            }),
        }
    }
    Ok(changes)
}

fn new_draft(
    context: &DraftingContext<'_>,
    id: Uuid,
    site_id: Option<Uuid>,
    totals: InvoiceTotals,
) -> Invoice {
    Invoice {
        id,
        team_id: context.customer.team_id,
        customer_id: context.customer.id,
        site_id,
        status: InvoiceStatus::Draft,
        one_off: false,
        issue_date: context.issue_date,
        due_date: context.due_date,
        currency: context.currency.clone(),
        totals,
        row_version: 1,
        created_at: context.now,
        updated_at: context.now,
    }
}

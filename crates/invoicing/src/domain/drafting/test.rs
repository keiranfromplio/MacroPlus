use chrono::TimeZone;

use super::*;
use crate::domain::models::{CustomerStatus, InvoiceLine, ProductKind, Quantity, ServiceInterval};

const TEAM: Uuid = Uuid::from_u128(0x10);
const CUSTOMER: Uuid = Uuid::from_u128(0x20);
const PRODUCT: Uuid = Uuid::from_u128(0x30);
const RATE: Uuid = Uuid::from_u128(0x40);
const SITE_A: Uuid = Uuid::from_u128(0x50);
const SITE_B: Uuid = Uuid::from_u128(0x51);

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 10, 12, 0, 0).unwrap()
}

fn customer(per_site: bool) -> Customer {
    Customer {
        id: CUSTOMER,
        team_id: TEAM,
        company_id: Uuid::from_u128(0x21),
        billing_email_to: Vec::new(),
        billing_email_cc: Vec::new(),
        billing_address: None,
        tax_number: None,
        due_day: None,
        invoice_per_site: per_site,
        status: CustomerStatus::Active,
        xero_contact_id: None,
        created_at: now(),
        updated_at: now(),
    }
}

fn pricing() -> LinePricing {
    let product = Product {
        id: PRODUCT,
        team_id: TEAM,
        kind: ProductKind::Service,
        sku: None,
        name: "Support plan".into(),
        unit: None,
        default_price_minor: 10_000,
        cost_minor: None,
        tax_rate_id: None,
        default_interval_months: Some(1),
        default_bill_in_advance: true,
        stock_tracked: false,
        serialised: false,
        xero_account_code: None,
        xero_item_code: None,
        archived_at: None,
        updated_at: now(),
    };
    LinePricing {
        products: HashMap::from([(PRODUCT, product)]),
        customer_prices: HashMap::new(),
        tax_rates: HashMap::from([(RATE, 2000)]),
        default_tax_rate_id: Some(RATE),
    }
}

fn service(id: u128, site_id: Option<Uuid>) -> RecurringService {
    RecurringService {
        id: Uuid::from_u128(id),
        team_id: TEAM,
        customer_id: CUSTOMER,
        site_id,
        product_id: PRODUCT,
        description: None,
        quantity: Quantity::ONE,
        price_override_minor: None,
        interval: ServiceInterval::Monthly,
        bill_in_advance: true,
        start_date: date(2026, 1, 1),
        end_date: None,
        status: RecurringStatus::Active,
        created_at: now(),
        updated_at: now(),
    }
}

struct Fixture {
    customer: Customer,
    currency: CurrencyCode,
    pricing: LinePricing,
    billed: HashSet<(Uuid, NaiveDate)>,
}

impl Fixture {
    fn new(per_site: bool) -> Self {
        Self {
            customer: customer(per_site),
            currency: CurrencyCode::parse("GBP").unwrap(),
            pricing: pricing(),
            billed: HashSet::new(),
        }
    }

    fn plan(
        &self,
        services: &[RecurringService],
        removed_service: Option<Uuid>,
        drafts: Vec<(Invoice, Vec<InvoiceLine>)>,
    ) -> Vec<DraftChange> {
        let context = DraftingContext {
            customer: &self.customer,
            issue_date: date(2026, 7, 1),
            due_date: date(2026, 7, 20),
            currency: &self.currency,
            services,
            pricing: &self.pricing,
            billed_elsewhere: &self.billed,
            removed_service,
            required_sites: &[],
            now: now(),
        };
        plan_drafts(&context, drafts).unwrap()
    }
}

fn stored(change: &DraftChange) -> (Invoice, Vec<InvoiceLine>) {
    (change.invoice.clone(), change.after.clone())
}

#[test]
fn the_open_draft_is_dated_the_first_of_next_month_in_the_team_zone() {
    let late_utc = Utc.with_ymd_and_hms(2026, 6, 30, 23, 30, 0).unwrap();
    assert_eq!(
        open_issue_date(late_utc, chrono_tz::UTC).unwrap(),
        date(2026, 7, 1)
    );
    // Already July in Auckland.
    assert_eq!(
        open_issue_date(late_utc, chrono_tz::Pacific::Auckland).unwrap(),
        date(2026, 8, 1)
    );
    let december = Utc.with_ymd_and_hms(2026, 12, 6, 9, 0, 0).unwrap();
    assert_eq!(
        open_issue_date(december, chrono_tz::UTC).unwrap(),
        date(2027, 1, 1)
    );
}

#[test]
fn the_due_date_is_the_due_day_on_or_after_the_issue_date() {
    let issue = date(2026, 7, 1);
    assert_eq!(
        due_date(issue, DueDay::new(20).unwrap()).unwrap(),
        date(2026, 7, 20)
    );
    assert_eq!(
        due_date(issue, DueDay::new(1).unwrap()).unwrap(),
        date(2026, 7, 1)
    );
    let mid = date(2026, 12, 15);
    assert_eq!(
        due_date(mid, DueDay::new(10).unwrap()).unwrap(),
        date(2027, 1, 10)
    );
}

#[test]
fn a_new_draft_gets_one_priced_line_per_due_service() {
    let fixture = Fixture::new(false);
    let changes = fixture.plan(&[service(1, None), service(2, None)], None, Vec::new());
    assert_eq!(changes.len(), 1);
    let change = &changes[0];
    assert_eq!(change.previous_version, None);
    assert_eq!(change.invoice.row_version, 1);
    assert_eq!(change.invoice.issue_date, date(2026, 7, 1));
    assert_eq!(change.invoice.due_date, date(2026, 7, 20));
    assert_eq!(change.after.len(), 2);
    let line = &change.after[0];
    assert_eq!(line.kind, LineKind::Recurring);
    assert_eq!(line.description, "Support plan");
    assert_eq!(
        line.period,
        Some(LinePeriod {
            start: date(2026, 7, 1),
            end: date(2026, 7, 31)
        })
    );
    assert_eq!(line.charge.unwrap().tax_basis_points, Some(2000));
    assert_eq!([change.after[0].position, change.after[1].position], [0, 1]);
    assert_eq!(change.invoice.totals.subtotal_minor, 20_000);
    assert_eq!(change.invoice.totals.tax_minor, 4_000);
    assert_eq!(change.invoice.totals.total_minor, 24_000);
}

#[test]
fn replanning_an_up_to_date_draft_changes_nothing() {
    let fixture = Fixture::new(false);
    let services = [service(1, None)];
    let first = fixture.plan(&services, None, Vec::new());
    let again = fixture.plan(&services, None, vec![stored(&first[0])]);
    assert!(again.is_empty());
}

#[test]
fn a_period_on_another_invoice_is_not_drafted_again() {
    let mut fixture = Fixture::new(false);
    fixture
        .billed
        .insert((Uuid::from_u128(1), date(2026, 7, 1)));
    let changes = fixture.plan(&[service(1, None)], None, Vec::new());
    assert_eq!(changes.len(), 1);
    assert!(changes[0].after.is_empty());
}

#[test]
fn a_service_change_reprices_its_line_and_bumps_the_version() {
    let fixture = Fixture::new(false);
    let mut services = [service(1, None)];
    let first = fixture.plan(&services, None, Vec::new());
    services[0].price_override_minor = Some(7_500);
    services[0].quantity = Quantity::from_thousandths(2_000).unwrap();
    let changes = fixture.plan(&services, None, vec![stored(&first[0])]);
    assert_eq!(changes.len(), 1);
    let change = &changes[0];
    assert_eq!(change.previous_version, Some(1));
    assert_eq!(change.invoice.row_version, 2);
    assert_eq!(change.after[0].id, first[0].after[0].id);
    assert_eq!(change.after[0].charge.unwrap().unit_price_minor, 7_500);
    assert_eq!(change.invoice.totals.subtotal_minor, 15_000);
    assert_eq!(change.lines_changed(), 1);
}

#[test]
fn a_hand_edited_line_keeps_its_content_and_stays_when_no_longer_due() {
    let fixture = Fixture::new(false);
    let mut services = [service(1, None)];
    let first = fixture.plan(&services, None, Vec::new());
    let (invoice, mut lines) = stored(&first[0]);
    lines[0].description = "Agreed wording".into();
    lines[0].hand_edited = true;

    services[0].price_override_minor = Some(1);
    let changes = fixture.plan(&services, None, vec![(invoice.clone(), lines.clone())]);
    assert!(
        changes.is_empty(),
        "an edited line does not follow its service"
    );

    services[0].status = RecurringStatus::Paused;
    let changes = fixture.plan(&services, None, vec![(invoice, lines)]);
    assert!(
        changes.is_empty(),
        "an edited line stays when its service pauses"
    );
}

#[test]
fn pausing_or_ending_a_service_removes_its_untouched_line() {
    let fixture = Fixture::new(false);
    let mut services = [service(1, None)];
    let first = fixture.plan(&services, None, Vec::new());

    services[0].status = RecurringStatus::Paused;
    let changes = fixture.plan(&services, None, vec![stored(&first[0])]);
    assert!(changes[0].after.is_empty());
    assert_eq!(changes[0].invoice.totals.total_minor, 0);

    services[0].status = RecurringStatus::Active;
    services[0].end_date = Some(date(2026, 6, 30));
    let changes = fixture.plan(&services, None, vec![stored(&first[0])]);
    assert!(changes[0].after.is_empty());
}

#[test]
fn a_deleted_service_takes_even_its_edited_line() {
    let fixture = Fixture::new(false);
    let services = [service(1, None)];
    let first = fixture.plan(&services, None, Vec::new());
    let (invoice, mut lines) = stored(&first[0]);
    lines[0].hand_edited = true;
    let changes = fixture.plan(&services, Some(Uuid::from_u128(1)), vec![(invoice, lines)]);
    assert!(changes[0].after.is_empty());
    assert_eq!(changes[0].lines_changed(), 1);
}

#[test]
fn other_lines_are_left_alone() {
    let fixture = Fixture::new(false);
    let services = [service(1, None)];
    let first = fixture.plan(&services, None, Vec::new());
    let (invoice, mut lines) = stored(&first[0]);
    let text = InvoiceLine {
        id: Uuid::from_u128(0x99),
        position: 5,
        kind: LineKind::Text,
        recurring_service_id: None,
        period: None,
        product_id: None,
        description: "Thank you".into(),
        charge: None,
        ..lines[0].clone()
    };
    lines.push(text.clone());
    let paused = [RecurringService {
        status: RecurringStatus::Paused,
        ..service(1, None)
    }];
    let changes = fixture.plan(&paused, None, vec![(invoice, lines)]);
    assert_eq!(changes[0].after, vec![text]);
}

#[test]
fn a_per_site_customer_gets_one_draft_per_site() {
    let fixture = Fixture::new(true);
    let changes = fixture.plan(
        &[
            service(1, Some(SITE_A)),
            service(2, Some(SITE_B)),
            service(3, None),
        ],
        None,
        Vec::new(),
    );
    let mut sites: Vec<Option<Uuid>> = changes
        .iter()
        .map(|change| change.invoice.site_id)
        .collect();
    sites.sort();
    assert_eq!(sites, vec![None, Some(SITE_A), Some(SITE_B)]);
    assert!(changes.iter().all(|change| change.after.len() == 1));
}

#[test]
fn a_customer_billed_as_one_gets_one_draft_whatever_the_sites() {
    let fixture = Fixture::new(false);
    let changes = fixture.plan(
        &[service(1, Some(SITE_A)), service(2, Some(SITE_B))],
        None,
        Vec::new(),
    );
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].invoice.site_id, None);
    // The line still says which site it is for.
    assert_eq!(changes[0].after[0].site_id, Some(SITE_A));
}

#[test]
fn a_service_moved_to_another_site_moves_its_line() {
    let fixture = Fixture::new(true);
    let mut services = [service(1, Some(SITE_A))];
    let first = fixture.plan(&services, None, Vec::new());
    services[0].site_id = Some(SITE_B);
    let changes = fixture.plan(&services, None, vec![stored(&first[0])]);
    assert_eq!(changes.len(), 2);
    let old = changes
        .iter()
        .find(|change| change.invoice.site_id == Some(SITE_A))
        .unwrap();
    let new = changes
        .iter()
        .find(|change| change.invoice.site_id == Some(SITE_B))
        .unwrap();
    assert!(old.after.is_empty());
    assert_eq!(new.previous_version, None);
    assert_eq!(new.after[0].id, first[0].after[0].id);
    assert_eq!(new.after[0].invoice_id, new.invoice.id);
}

#[test]
fn an_arrears_service_starts_its_draft_before_its_first_line() {
    let fixture = Fixture::new(false);
    let arrears = RecurringService {
        bill_in_advance: false,
        start_date: date(2026, 7, 1),
        ..service(1, None)
    };
    let changes = fixture.plan(&[arrears], None, Vec::new());
    assert_eq!(changes.len(), 1);
    assert!(changes[0].after.is_empty());
}

#[test]
fn a_customer_price_applies_and_a_service_price_beats_it() {
    let mut fixture = Fixture::new(false);
    fixture.pricing.customer_prices.insert(PRODUCT, 9_000);
    let priced = RecurringService {
        price_override_minor: Some(8_000),
        ..service(2, None)
    };
    let changes = fixture.plan(&[service(1, None), priced], None, Vec::new());
    let prices: Vec<i64> = changes[0]
        .after
        .iter()
        .map(|line| line.charge.unwrap().unit_price_minor)
        .collect();
    assert_eq!(prices, vec![9_000, 8_000]);
}

#[test]
fn an_arrears_service_ended_mid_quarter_bills_its_full_price_up_to_the_end_date() {
    // The web's `nextInvoiceDate` puts this line on 1 July too
    // (`core/recurring.ts`): the 1st after the end date, not quarter end.
    let fixture = Fixture::new(false);
    let mut quarterly = service(1, None);
    quarterly.interval = ServiceInterval::Quarterly;
    quarterly.bill_in_advance = false;
    quarterly.start_date = date(2026, 1, 1);
    quarterly.end_date = Some(date(2026, 6, 10));

    let changes = fixture.plan(&[quarterly], None, Vec::new());
    let line = &changes[0].after[0];
    assert_eq!(
        line.period,
        Some(LinePeriod {
            start: date(2026, 4, 1),
            end: date(2026, 6, 10)
        })
    );
    // Not pro-rated: the whole quarter's price.
    assert_eq!(line.charge.unwrap().unit_price_minor, 10_000);
    assert_eq!(changes[0].invoice.totals.subtotal_minor, 10_000);
}

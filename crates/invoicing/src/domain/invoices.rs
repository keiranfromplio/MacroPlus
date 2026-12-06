//! Invoice use cases: recurring services, draft invoices and their lines.
//!
//! Every call is admitted like the rest of invoicing (a person, rollout on,
//! invoicing access); members with access may do all of it, since nothing
//! here approves or sends. Every change to an invoice runs in one
//! transaction that checks the version the caller read, keeps the totals
//! equal to the lines and appends to the audit trail. Adding, changing or
//! deleting a recurring service updates the customer's open drafts in the
//! same transaction.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::{
    auth::InvoicingTeamReceipt,
    drafting::{DraftChange, DraftingContext, LinePricing, due_date, open_issue_date, plan_drafts},
    invoice_ports::{InvoiceRepository, InvoiceStore},
    models::{
        CurrencyCode, Customer, DueDay, Invoice, InvoiceEvent, InvoiceEventKind,
        InvoiceHeaderPatch, InvoiceLine, InvoicePage, InvoiceQuery, InvoiceStatus,
        InvoiceWithLines, InvoicingError, LineCharge, LineKind, LinePatch, MAX_INVOICE_EVENTS,
        MAX_INVOICE_LINES, MAX_RECURRING_SERVICES, MAX_TAX_RATES, NewInvoiceLine,
        NewRecurringService, Quantity, RecurringService, RecurringServicePatch, invoice_totals,
        line_description,
    },
    ports::InvoicingRepository,
    schedule::BillingPeriod,
    service::InvoicingServiceImpl,
};

/// A one-off invoice a person drafts with any date.
#[derive(Debug, Clone)]
pub struct NewOneOffInvoice {
    /// The customer.
    pub customer_id: Uuid,
    /// The site, for a customer billed per site.
    pub site_id: Option<Uuid>,
    /// Issue date.
    pub issue_date: NaiveDate,
    /// Due date; `None` uses the due day on or after the issue date.
    pub due_date: Option<NaiveDate>,
}

/// The invoice use cases. Object safe (`async_trait`): the GraphQL adapter
/// reaches them through `Arc<dyn InvoicingService>`.
#[async_trait::async_trait]
pub trait InvoiceService: Send + Sync {
    /// A customer's recurring services, oldest first.
    async fn recurring_services(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
    ) -> Result<Vec<RecurringService>, InvoicingError>;

    /// One recurring service.
    async fn recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<RecurringService, InvoicingError>;

    /// Add a recurring service; the open draft gains its line if one is due.
    async fn create_recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        service: NewRecurringService,
    ) -> Result<RecurringService, InvoicingError>;

    /// Change or end a recurring service; the open draft follows.
    async fn update_recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: RecurringServicePatch,
    ) -> Result<RecurringService, InvoicingError>;

    /// Delete a recurring service and its lines on the open drafts; refused
    /// once another invoice bills it (end it instead).
    async fn delete_recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError>;

    /// A page of the team's invoices, newest issue date first.
    async fn invoices(
        &self,
        team: &InvoicingTeamReceipt,
        query: InvoiceQuery,
    ) -> Result<InvoicePage, InvoicingError>;

    /// One invoice.
    async fn invoice(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<Invoice, InvoicingError>;

    /// An invoice's lines in order.
    async fn invoice_lines(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
    ) -> Result<Vec<InvoiceLine>, InvoicingError>;

    /// An invoice's audit trail, newest first.
    async fn invoice_events(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
    ) -> Result<Vec<InvoiceEvent>, InvoicingError>;

    /// The customer's (or site's) open monthly draft, if it exists.
    async fn open_draft(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        site_id: Option<Uuid>,
    ) -> Result<Option<Invoice>, InvoicingError>;

    /// The customer's (or site's) open monthly draft, made if missing, with
    /// every recurring line due on it.
    async fn ensure_open_draft(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        site_id: Option<Uuid>,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Draft a one-off invoice with any date.
    async fn create_one_off_invoice(
        &self,
        team: &InvoicingTeamReceipt,
        invoice: NewOneOffInvoice,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Delete a draft read at `row_version`.
    async fn delete_draft(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        row_version: i64,
    ) -> Result<(), InvoicingError>;

    /// Change a draft's site, issue date or due date.
    async fn update_header(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        row_version: i64,
        patch: InvoiceHeaderPatch,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Add a product, labour or text line, at its index or the end.
    async fn add_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        row_version: i64,
        line: NewInvoiceLine,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Change a line; a changed recurring line stops following its service.
    async fn update_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        line_id: Uuid,
        row_version: i64,
        patch: LinePatch,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Remove a line. A recurring line follows its service, so it is
    /// changed through the service instead.
    async fn remove_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        line_id: Uuid,
        row_version: i64,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Put the lines in the order of `line_ids`, which names every line once.
    async fn reorder_lines(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        row_version: i64,
        line_ids: Vec<Uuid>,
    ) -> Result<InvoiceWithLines, InvoicingError>;

    /// Make a hand-edited recurring line follow its service again.
    async fn reset_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        line_id: Uuid,
        row_version: i64,
    ) -> Result<InvoiceWithLines, InvoicingError>;
}

/// The settings drafting needs: present once invoicing is switched on,
/// which needs a currency and a time zone.
#[derive(Debug, Clone)]
pub(crate) struct DraftingSettings {
    pub(crate) currency: CurrencyCode,
    pub(crate) time_zone: Tz,
    pub(crate) due_day: DueDay,
    pub(crate) default_tax_rate_id: Option<Uuid>,
}

/// The team's drafting settings; `None` while invoicing is off.
pub(crate) async fn drafting_settings(
    repo: &impl InvoicingRepository,
    team_id: Uuid,
) -> Result<Option<DraftingSettings>, InvoicingError> {
    let Some(settings) = repo.settings(team_id).await? else {
        return Ok(None);
    };
    let (true, Some(currency), Some(time_zone)) =
        (settings.enabled, settings.currency, settings.time_zone)
    else {
        return Ok(None);
    };
    Ok(Some(DraftingSettings {
        currency,
        time_zone,
        due_day: settings.due_day,
        default_tax_rate_id: settings.default_tax_rate_id,
    }))
}

fn invoicing_off() -> InvoicingError {
    InvoicingError::Invalid(
        "switch invoicing on, with a currency and time zone, before drafting invoices".into(),
    )
}

/// The team's tax rates as basis points by id.
pub(crate) async fn tax_rates(
    repo: &impl InvoicingRepository,
    team_id: Uuid,
) -> Result<HashMap<Uuid, u16>, InvoicingError> {
    let limit = i64::try_from(MAX_TAX_RATES).unwrap_or(i64::MAX);
    Ok(repo
        .tax_rates(team_id, limit)
        .await?
        .into_iter()
        .map(|rate| (rate.id, rate.rate_basis_points))
        .collect())
}

fn limit(max: usize) -> i64 {
    i64::try_from(max).unwrap_or(i64::MAX)
}

/// Line pricing for `product_ids` of `customer_id`, read in the store.
async fn line_pricing(
    store: &mut impl InvoiceStore,
    team_id: Uuid,
    customer_id: Uuid,
    product_ids: &[Uuid],
    tax_rates: HashMap<Uuid, u16>,
    default_tax_rate_id: Option<Uuid>,
) -> Result<LinePricing, InvoicingError> {
    let products = store.products(team_id, product_ids).await?;
    let prices = store
        .customer_prices(team_id, customer_id, product_ids)
        .await?;
    Ok(LinePricing {
        products: products
            .into_iter()
            .map(|product| (product.id, product))
            .collect(),
        customer_prices: prices
            .into_iter()
            .map(|price| (price.product_id, price.price_minor))
            .collect(),
        tax_rates,
        default_tax_rate_id,
    })
}

/// What [`sync_open_drafts`] changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncSummary {
    /// Drafts made.
    pub drafts_created: usize,
    /// Existing drafts changed.
    pub drafts_changed: usize,
    /// Lines added, changed or removed.
    pub lines_changed: usize,
}

/// Who a sync acts for, and what it must do beyond following the services.
pub(crate) struct SyncRequest<'a> {
    pub(crate) customer: &'a Customer,
    pub(crate) settings: &'a DraftingSettings,
    pub(crate) tax_rates: HashMap<Uuid, u16>,
    pub(crate) actor: Option<String>,
    pub(crate) removed_service: Option<Uuid>,
    pub(crate) required_sites: &'a [Option<Uuid>],
    pub(crate) now: DateTime<Utc>,
}

/// Make the customer's open drafts hold one line for every recurring
/// service due on them, inside `store`'s transaction with the customer
/// locked. Safe to repeat: a second run changes nothing.
pub(crate) async fn sync_open_drafts(
    store: &mut impl InvoiceStore,
    request: SyncRequest<'_>,
) -> Result<SyncSummary, InvoicingError> {
    let customer = request.customer;
    let team_id = customer.team_id;
    let issue_date = open_issue_date(request.now, request.settings.time_zone)?;
    let due = due_date(
        issue_date,
        customer.due_day.unwrap_or(request.settings.due_day),
    )?;

    let services = store
        .customer_services(team_id, customer.id, limit(MAX_RECURRING_SERVICES))
        .await?;
    let mut product_ids: Vec<Uuid> = services.iter().map(|service| service.product_id).collect();
    product_ids.sort_unstable();
    product_ids.dedup();
    let pricing = line_pricing(
        store,
        team_id,
        customer.id,
        &product_ids,
        request.tax_rates,
        request.settings.default_tax_rate_id,
    )
    .await?;

    let mut drafts = Vec::new();
    for invoice in store
        .lock_open_drafts(team_id, customer.id, issue_date)
        .await?
    {
        let lines = store
            .lines(team_id, invoice.id, limit(MAX_INVOICE_LINES))
            .await?;
        drafts.push((invoice, lines));
    }

    // The periods due on this date, to see which are billed elsewhere.
    let mut period_starts: Vec<NaiveDate> = services
        .iter()
        .filter_map(|service| service.schedule().period_due_on(issue_date))
        .map(|period| period.start)
        .collect();
    period_starts.sort_unstable();
    period_starts.dedup();
    let service_ids: Vec<Uuid> = services.iter().map(|service| service.id).collect();
    let draft_ids: HashSet<Uuid> = drafts.iter().map(|(invoice, _)| invoice.id).collect();
    let billed_elsewhere: HashSet<(Uuid, NaiveDate)> = store
        .billed_periods(team_id, &service_ids, &period_starts)
        .await?
        .into_iter()
        .filter(|billed| !draft_ids.contains(&billed.invoice_id))
        .map(|billed| (billed.recurring_service_id, billed.period_start))
        .collect();

    let changes = plan_drafts(
        &DraftingContext {
            customer,
            issue_date,
            due_date: due,
            currency: &request.settings.currency,
            services: &services,
            pricing: &pricing,
            billed_elsewhere: &billed_elsewhere,
            removed_service: request.removed_service,
            required_sites: request.required_sites,
            now: request.now,
        },
        drafts,
    )?;
    write_draft_changes(store, &changes, request.actor, request.now).await
}

async fn write_draft_changes(
    store: &mut impl InvoiceStore,
    changes: &[DraftChange],
    actor: Option<String>,
    now: DateTime<Utc>,
) -> Result<SyncSummary, InvoicingError> {
    let mut summary = SyncSummary::default();
    for change in changes {
        summary.lines_changed += change.lines_changed();
        let kind = match change.previous_version {
            None => {
                store.insert_invoice(&change.invoice, &change.after).await?;
                summary.drafts_created += 1;
                InvoiceEventKind::Drafted
            }
            Some(previous) => {
                store
                    .save_invoice(previous, &change.invoice, &change.before, &change.after)
                    .await?;
                summary.drafts_changed += 1;
                InvoiceEventKind::RecurringSynced
            }
        };
        store
            .insert_event(&InvoiceEvent::new(
                &change.invoice,
                actor.clone(),
                kind,
                None,
                now,
            ))
            .await?;
    }
    Ok(summary)
}

/// The person a call acts for, as the audit trail records them.
fn actor(team: &InvoicingTeamReceipt) -> Result<String, InvoicingError> {
    team.member()
        .map(|user| user.as_ref().to_owned())
        .ok_or(InvoicingError::AccessDenied)
}

fn record_ids(name: &'static str, id: Uuid) {
    tracing::Span::current().record(name, tracing::field::display(id));
}

/// A site must be the customer's.
async fn require_site_of(
    store: &mut impl InvoiceStore,
    team_id: Uuid,
    customer_id: Uuid,
    site_id: Option<Uuid>,
) -> Result<(), InvoicingError> {
    let Some(site_id) = site_id else {
        return Ok(());
    };
    match store.site(team_id, site_id).await? {
        Some(site) if site.customer_id == customer_id => Ok(()),
        _ => Err(InvoicingError::NotFound("site")),
    }
}

/// The draft (by site, or none) an invoice for `customer` goes on.
fn draft_site(customer: &Customer, site_id: Option<Uuid>) -> Result<Option<Uuid>, InvoicingError> {
    if customer.invoice_per_site || site_id.is_none() {
        Ok(site_id)
    } else {
        Err(InvoicingError::Invalid(
            "this customer gets one invoice for all sites; a site is a label on a line".into(),
        ))
    }
}

/// A draft locked for a change, with its lines.
struct Editing<S> {
    store: S,
    invoice: Invoice,
    before: Vec<InvoiceLine>,
}

impl<R: InvoicingRepository + InvoiceRepository> InvoicingServiceImpl<R> {
    /// Open a transaction holding the draft read at `row_version`.
    async fn edit(
        &self,
        team_id: Uuid,
        invoice_id: Uuid,
        row_version: i64,
    ) -> Result<Editing<R::Store>, InvoicingError> {
        let mut store = self.repo.begin().await?;
        let invoice = store
            .lock_invoice(team_id, invoice_id)
            .await?
            .ok_or(InvoicingError::NotFound("invoice"))?;
        invoice.check_editable(row_version)?;
        let before = store
            .lines(team_id, invoice_id, limit(MAX_INVOICE_LINES))
            .await?;
        Ok(Editing {
            store,
            invoice,
            before,
        })
    }

    /// Store `after` as the draft's lines, with new totals and version and an
    /// audit entry, and commit.
    async fn finish(
        &self,
        editing: Editing<R::Store>,
        after: Vec<InvoiceLine>,
        actor: String,
        kind: InvoiceEventKind,
        line_id: Option<Uuid>,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        let Editing {
            mut store,
            invoice,
            before,
        } = editing;
        let now = Utc::now();
        let previous = invoice.row_version;
        let invoice = Invoice {
            totals: invoice_totals(&after)?,
            row_version: previous + 1,
            updated_at: now,
            ..invoice
        };
        store
            .save_invoice(previous, &invoice, &before, &after)
            .await?;
        store
            .insert_event(&InvoiceEvent::new(
                &invoice,
                Some(actor),
                kind,
                line_id,
                now,
            ))
            .await?;
        store.commit().await?;
        Ok(InvoiceWithLines {
            invoice,
            lines: after,
        })
    }

    /// Line pricing for one draft's customer and products.
    async fn pricing_for(
        &self,
        store: &mut R::Store,
        invoice: &Invoice,
        product_ids: &[Uuid],
    ) -> Result<LinePricing, InvoicingError> {
        let team_id = invoice.team_id;
        let settings = self.repo.settings(team_id).await?;
        let rates = tax_rates(&self.repo, team_id).await?;
        line_pricing(
            store,
            team_id,
            invoice.customer_id,
            product_ids,
            rates,
            settings.and_then(|settings| settings.default_tax_rate_id),
        )
        .await
    }

    /// Lock the customer, change its services with `change`, and bring its
    /// open drafts up to date, in one transaction.
    async fn change_services(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        removed_service: Option<Uuid>,
        change: ServiceChange,
    ) -> Result<Option<RecurringService>, InvoicingError> {
        let team_id = team.team_id();
        let actor = actor(team)?;
        let settings = drafting_settings(&self.repo, team_id).await?;
        let rates = tax_rates(&self.repo, team_id).await?;
        let mut store = self.repo.begin().await?;
        let customer = store
            .lock_customer(team_id, customer_id)
            .await?
            .ok_or(InvoicingError::NotFound("customer"))?;

        let saved = match change {
            ServiceChange::Insert(service) => {
                require_site_of(&mut store, team_id, customer_id, service.site_id).await?;
                store.insert_service(&service).await?;
                Some(service)
            }
            ServiceChange::Update(id, patch) => {
                let current = store
                    .customer_services(team_id, customer_id, limit(MAX_RECURRING_SERVICES))
                    .await?
                    .into_iter()
                    .find(|service| service.id == id)
                    .ok_or(InvoicingError::NotFound("recurring service"))?;
                let next = RecurringService {
                    updated_at: Utc::now(),
                    ..current.apply(*patch)?
                };
                require_site_of(&mut store, team_id, customer_id, next.site_id).await?;
                store.update_service(&next).await?;
                Some(next)
            }
            ServiceChange::Delete => None,
        };

        // Without settings there are no drafts to follow the services.
        if let Some(settings) = &settings {
            sync_open_drafts(
                &mut store,
                SyncRequest {
                    customer: &customer,
                    settings,
                    tax_rates: rates,
                    actor: Some(actor),
                    removed_service,
                    required_sites: &[],
                    now: Utc::now(),
                },
            )
            .await?;
        }
        if let Some(id) = removed_service {
            store.delete_service(team_id, id).await?;
        }
        store.commit().await?;
        Ok(saved)
    }
}

/// A change to a customer's recurring services.
enum ServiceChange {
    Insert(RecurringService),
    Update(Uuid, Box<RecurringServicePatch>),
    Delete,
}

/// The charge of a non-text line a person adds.
/// Number the lines 0, 1, 2... in their order.
fn renumber(lines: &mut [InvoiceLine]) {
    for (position, line) in lines.iter_mut().enumerate() {
        line.position = i32::try_from(position).unwrap_or(i32::MAX);
    }
}

fn new_charge(
    line: &NewInvoiceLine,
    pricing: &LinePricing,
    product: Option<&crate::domain::models::Product>,
) -> Result<LineCharge, InvoicingError> {
    let unit_price_minor = match (line.unit_price_minor, product) {
        (Some(price), _) => price,
        (None, Some(product)) => pricing.unit_price(product, None, None),
        (None, None) => {
            return Err(InvoicingError::Invalid(
                "a line without a product needs a unit price".into(),
            ));
        }
    };
    let (tax_rate_id, tax_basis_points) = pricing.tax(line.tax_rate_id, product)?;
    Ok(LineCharge {
        quantity: line.quantity.unwrap_or(Quantity::ONE),
        unit_price_minor,
        tax_rate_id,
        tax_basis_points,
    })
}

#[async_trait::async_trait]
impl<R: InvoicingRepository + InvoiceRepository> InvoiceService for InvoicingServiceImpl<R> {
    #[tracing::instrument(name = "invoicing.recurring_services", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, count = tracing::field::Empty), err)]
    async fn recurring_services(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
    ) -> Result<Vec<RecurringService>, InvoicingError> {
        self.admit(team).await?;
        self.require_customer(team.team_id(), customer_id).await?;
        let services = self
            .repo
            .recurring_services(team.team_id(), customer_id, limit(MAX_RECURRING_SERVICES))
            .await?;
        tracing::Span::current().record("count", i64::try_from(services.len()).unwrap_or(0));
        Ok(services)
    }

    #[tracing::instrument(name = "invoicing.recurring_service", skip_all, fields(team_id = tracing::field::Empty, recurring_service_id = %id), err)]
    async fn recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<RecurringService, InvoicingError> {
        self.admit(team).await?;
        self.repo
            .recurring_service(team.team_id(), id)
            .await?
            .ok_or(InvoicingError::NotFound("recurring service"))
    }

    #[tracing::instrument(name = "invoicing.create_recurring_service", skip_all, fields(team_id = tracing::field::Empty, customer_id = %service.customer_id, recurring_service_id = tracing::field::Empty), err)]
    async fn create_recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        service: NewRecurringService,
    ) -> Result<RecurringService, InvoicingError> {
        self.admit(team).await?;
        let team_id = team.team_id();
        let customer_id = service.customer_id;
        let product = self.require_product(team_id, service.product_id).await?;
        if product.archived_at.is_some() {
            return Err(InvoicingError::Invalid(
                "an archived product can't start a recurring service".into(),
            ));
        }
        let existing = self
            .repo
            .recurring_services(team_id, customer_id, limit(MAX_RECURRING_SERVICES))
            .await?;
        if existing.len() >= MAX_RECURRING_SERVICES {
            return Err(InvoicingError::Invalid(format!(
                "a customer has at most {MAX_RECURRING_SERVICES} recurring services"
            )));
        }
        let service = service.into_service(&product, Utc::now())?;
        record_ids("recurring_service_id", service.id);
        self.change_services(team, customer_id, None, ServiceChange::Insert(service))
            .await?
            .ok_or_else(|| InvoicingError::internal(std::io::Error::other("service not saved")))
    }

    #[tracing::instrument(name = "invoicing.update_recurring_service", skip_all, fields(team_id = tracing::field::Empty, recurring_service_id = %id), err)]
    async fn update_recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        patch: RecurringServicePatch,
    ) -> Result<RecurringService, InvoicingError> {
        self.admit(team).await?;
        let service = self
            .repo
            .recurring_service(team.team_id(), id)
            .await?
            .ok_or(InvoicingError::NotFound("recurring service"))?;
        self.change_services(
            team,
            service.customer_id,
            None,
            ServiceChange::Update(id, Box::new(patch)),
        )
        .await?
        .ok_or_else(|| InvoicingError::internal(std::io::Error::other("service not saved")))
    }

    #[tracing::instrument(name = "invoicing.delete_recurring_service", skip_all, fields(team_id = tracing::field::Empty, recurring_service_id = %id), err)]
    async fn delete_recurring_service(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<(), InvoicingError> {
        self.admit(team).await?;
        let service = self
            .repo
            .recurring_service(team.team_id(), id)
            .await?
            .ok_or(InvoicingError::NotFound("recurring service"))?;
        self.change_services(team, service.customer_id, Some(id), ServiceChange::Delete)
            .await?;
        Ok(())
    }

    #[tracing::instrument(name = "invoicing.invoices", skip_all, fields(team_id = tracing::field::Empty, count = tracing::field::Empty), err)]
    async fn invoices(
        &self,
        team: &InvoicingTeamReceipt,
        query: InvoiceQuery,
    ) -> Result<InvoicePage, InvoicingError> {
        self.admit(team).await?;
        let query = query.validated()?;
        let page = self.repo.invoices(team.team_id(), &query).await?;
        tracing::Span::current().record("count", i64::try_from(page.invoices.len()).unwrap_or(0));
        Ok(page)
    }

    #[tracing::instrument(name = "invoicing.invoice", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %id), err)]
    async fn invoice(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
    ) -> Result<Invoice, InvoicingError> {
        self.admit(team).await?;
        self.repo
            .invoice(team.team_id(), id)
            .await?
            .ok_or(InvoicingError::NotFound("invoice"))
    }

    #[tracing::instrument(name = "invoicing.invoice_lines", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id, count = tracing::field::Empty), err)]
    async fn invoice_lines(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
    ) -> Result<Vec<InvoiceLine>, InvoicingError> {
        self.admit(team).await?;
        let lines = self
            .repo
            .invoice_lines(team.team_id(), invoice_id, limit(MAX_INVOICE_LINES))
            .await?;
        tracing::Span::current().record("count", i64::try_from(lines.len()).unwrap_or(0));
        Ok(lines)
    }

    #[tracing::instrument(name = "invoicing.invoice_events", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id), err)]
    async fn invoice_events(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
    ) -> Result<Vec<InvoiceEvent>, InvoicingError> {
        self.admit(team).await?;
        self.repo
            .invoice_events(team.team_id(), invoice_id, limit(MAX_INVOICE_EVENTS))
            .await
    }

    #[tracing::instrument(name = "invoicing.open_draft", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id), err)]
    async fn open_draft(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        site_id: Option<Uuid>,
    ) -> Result<Option<Invoice>, InvoicingError> {
        self.admit(team).await?;
        let team_id = team.team_id();
        let customer = self.require_customer(team_id, customer_id).await?;
        let site_id = draft_site(&customer, site_id)?;
        let Some(settings) = drafting_settings(&self.repo, team_id).await? else {
            return Ok(None);
        };
        let issue_date = open_issue_date(Utc::now(), settings.time_zone)?;
        self.repo
            .open_draft(team_id, customer_id, site_id, issue_date)
            .await
    }

    #[tracing::instrument(name = "invoicing.ensure_open_draft", skip_all, fields(team_id = tracing::field::Empty, customer_id = %customer_id, invoice_id = tracing::field::Empty), err)]
    async fn ensure_open_draft(
        &self,
        team: &InvoicingTeamReceipt,
        customer_id: Uuid,
        site_id: Option<Uuid>,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let team_id = team.team_id();
        let actor = actor(team)?;
        let settings = drafting_settings(&self.repo, team_id)
            .await?
            .ok_or_else(invoicing_off)?;
        let rates = tax_rates(&self.repo, team_id).await?;
        let now = Utc::now();

        let mut store = self.repo.begin().await?;
        let customer = store
            .lock_customer(team_id, customer_id)
            .await?
            .ok_or(InvoicingError::NotFound("customer"))?;
        let site_id = draft_site(&customer, site_id)?;
        require_site_of(&mut store, team_id, customer_id, site_id).await?;
        sync_open_drafts(
            &mut store,
            SyncRequest {
                customer: &customer,
                settings: &settings,
                tax_rates: rates,
                actor: Some(actor),
                removed_service: None,
                required_sites: &[site_id],
                now,
            },
        )
        .await?;
        store.commit().await?;

        let issue_date = open_issue_date(now, settings.time_zone)?;
        let invoice = self
            .repo
            .open_draft(team_id, customer_id, site_id, issue_date)
            .await?
            .ok_or(InvoicingError::NotFound("invoice"))?;
        record_ids("invoice_id", invoice.id);
        let lines = self
            .repo
            .invoice_lines(team_id, invoice.id, limit(MAX_INVOICE_LINES))
            .await?;
        Ok(InvoiceWithLines { invoice, lines })
    }

    #[tracing::instrument(name = "invoicing.create_one_off_invoice", skip_all, fields(team_id = tracing::field::Empty, customer_id = %request.customer_id, invoice_id = tracing::field::Empty), err)]
    async fn create_one_off_invoice(
        &self,
        team: &InvoicingTeamReceipt,
        request: NewOneOffInvoice,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let team_id = team.team_id();
        let actor = actor(team)?;
        let settings = drafting_settings(&self.repo, team_id)
            .await?
            .ok_or_else(invoicing_off)?;
        let now = Utc::now();

        let mut store = self.repo.begin().await?;
        let customer = store
            .lock_customer(team_id, request.customer_id)
            .await?
            .ok_or(InvoicingError::NotFound("customer"))?;
        let site_id = draft_site(&customer, request.site_id)?;
        require_site_of(&mut store, team_id, customer.id, site_id).await?;
        let due = match request.due_date {
            Some(due) => due,
            None => due_date(
                request.issue_date,
                customer.due_day.unwrap_or(settings.due_day),
            )?,
        };
        if due < request.issue_date {
            return Err(InvoicingError::Invalid(
                "the due date can't be before the issue date".into(),
            ));
        }
        let invoice = Invoice {
            id: Uuid::now_v7(),
            team_id,
            customer_id: customer.id,
            site_id,
            status: InvoiceStatus::Draft,
            one_off: true,
            issue_date: request.issue_date,
            due_date: due,
            currency: settings.currency,
            totals: Default::default(),
            row_version: 1,
            created_at: now,
            updated_at: now,
        };
        record_ids("invoice_id", invoice.id);
        store.insert_invoice(&invoice, &[]).await?;
        store
            .insert_event(&InvoiceEvent::new(
                &invoice,
                Some(actor),
                InvoiceEventKind::Drafted,
                None,
                now,
            ))
            .await?;
        store.commit().await?;
        Ok(InvoiceWithLines {
            invoice,
            lines: Vec::new(),
        })
    }

    #[tracing::instrument(name = "invoicing.delete_draft", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %id), err)]
    async fn delete_draft(
        &self,
        team: &InvoicingTeamReceipt,
        id: Uuid,
        row_version: i64,
    ) -> Result<(), InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let Editing {
            mut store, invoice, ..
        } = self.edit(team.team_id(), id, row_version).await?;
        store.delete_invoice(team.team_id(), id).await?;
        let gone = Invoice {
            row_version: invoice.row_version + 1,
            ..invoice
        };
        store
            .insert_event(&InvoiceEvent::new(
                &gone,
                Some(actor),
                InvoiceEventKind::Deleted,
                None,
                Utc::now(),
            ))
            .await?;
        store.commit().await
    }

    #[tracing::instrument(name = "invoicing.update_header", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id), err)]
    async fn update_header(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        row_version: i64,
        patch: InvoiceHeaderPatch,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let team_id = team.team_id();
        let mut editing = self.edit(team_id, invoice_id, row_version).await?;
        let invoice = editing.invoice.clone();
        let issue_date = patch.issue_date.unwrap_or(invoice.issue_date);
        let site_id = patch.site_id.unwrap_or(invoice.site_id);
        if !invoice.one_off && (issue_date != invoice.issue_date || site_id != invoice.site_id) {
            return Err(InvoicingError::Invalid(
                "a monthly draft keeps its issue date and site; draft a one-off invoice instead"
                    .into(),
            ));
        }
        let customer = editing
            .store
            .lock_customer(team_id, invoice.customer_id)
            .await?
            .ok_or(InvoicingError::NotFound("customer"))?;
        let site_id = draft_site(&customer, site_id)?;
        require_site_of(&mut editing.store, team_id, customer.id, site_id).await?;
        let due_date = patch.due_date.unwrap_or(invoice.due_date);
        if due_date < issue_date {
            return Err(InvoicingError::Invalid(
                "the due date can't be before the issue date".into(),
            ));
        }
        // A site's invoice holds only that site's lines.
        let after = editing
            .before
            .iter()
            .map(|line| InvoiceLine {
                site_id: if site_id.is_some() {
                    site_id
                } else {
                    line.site_id
                },
                ..line.clone()
            })
            .collect();
        editing.invoice = Invoice {
            site_id,
            issue_date,
            due_date,
            ..invoice
        };
        self.finish(editing, after, actor, InvoiceEventKind::HeaderEdited, None)
            .await
    }

    #[tracing::instrument(name = "invoicing.add_line", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id, line_id = tracing::field::Empty), err)]
    async fn add_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        row_version: i64,
        line: NewInvoiceLine,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let team_id = team.team_id();
        let mut editing = self.edit(team_id, invoice_id, row_version).await?;
        if editing.before.len() >= MAX_INVOICE_LINES {
            return Err(InvoicingError::Invalid(format!(
                "an invoice has at most {MAX_INVOICE_LINES} lines"
            )));
        }

        // A per-site invoice's lines are all its site's.
        let invoice = editing.invoice.clone();
        let site_id = match (invoice.site_id, line.site_id) {
            (Some(own), Some(asked)) if own != asked => {
                return Err(InvoicingError::Invalid(
                    "a line on a site's invoice is for that site".into(),
                ));
            }
            (Some(own), _) => Some(own),
            (None, asked) => asked,
        };
        require_site_of(&mut editing.store, team_id, invoice.customer_id, site_id).await?;

        let product_ids: Vec<Uuid> = line.product_id.into_iter().collect();
        let pricing = self
            .pricing_for(&mut editing.store, &invoice, &product_ids)
            .await?;
        let product = line.product_id.map(|id| pricing.product(id)).transpose()?;
        if product.is_some_and(|product| product.archived_at.is_some()) {
            return Err(InvoicingError::Invalid(
                "an archived product can't be added to an invoice".into(),
            ));
        }
        let description = line_description(line.description.clone())?
            .or_else(|| product.map(|product| product.name.clone()))
            .ok_or_else(|| InvoicingError::Invalid("a line needs a description".into()))?;
        let charge = match line.kind {
            LineKind::Recurring => {
                return Err(InvoicingError::Invalid(
                    "recurring lines come from recurring services".into(),
                ));
            }
            LineKind::Product if product.is_none() => {
                return Err(InvoicingError::Invalid(
                    "a product line needs a product".into(),
                ));
            }
            LineKind::Text => {
                if line.quantity.is_some()
                    || line.unit_price_minor.is_some()
                    || line.product_id.is_some()
                {
                    return Err(InvoicingError::Invalid(
                        "a text line has no product, quantity or price".into(),
                    ));
                }
                None
            }
            LineKind::Product | LineKind::Labour => Some(new_charge(&line, &pricing, product)?),
        };

        let new_line = InvoiceLine {
            id: Uuid::now_v7(),
            team_id,
            invoice_id,
            position: editing
                .before
                .iter()
                .map(|line| line.position)
                .max()
                .map_or(0, |max| max.saturating_add(1)),
            kind: line.kind,
            site_id,
            recurring_service_id: None,
            period: None,
            product_id: line.product_id,
            description,
            charge,
            hand_edited: false,
            task_id: None,
        };
        record_ids("line_id", new_line.id);
        let line_id = new_line.id;
        let mut after = editing.before.clone();
        match line.index.map(usize::from) {
            Some(index) if index < after.len() => {
                after.insert(index, new_line);
                renumber(&mut after);
            }
            _ => after.push(new_line),
        }
        self.finish(
            editing,
            after,
            actor,
            InvoiceEventKind::LineAdded,
            Some(line_id),
        )
        .await
    }

    #[tracing::instrument(name = "invoicing.update_line", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id, line_id = %line_id), err)]
    async fn update_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        line_id: Uuid,
        row_version: i64,
        patch: LinePatch,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let team_id = team.team_id();
        let mut editing = self.edit(team_id, invoice_id, row_version).await?;
        let invoice = editing.invoice.clone();
        let mut line = editing
            .before
            .iter()
            .find(|line| line.id == line_id)
            .cloned()
            .ok_or(InvoicingError::NotFound("line"))?;
        let original = line.clone();

        if let Some(description) = patch.description {
            line.description = line_description(Some(description))?
                .ok_or_else(|| InvoicingError::Invalid("a line needs a description".into()))?;
        }
        if let Some(site_id) = patch.site_id {
            if invoice.site_id.is_some() && site_id != invoice.site_id {
                return Err(InvoicingError::Invalid(
                    "a line on a site's invoice is for that site".into(),
                ));
            }
            require_site_of(&mut editing.store, team_id, invoice.customer_id, site_id).await?;
            line.site_id = site_id;
        }

        let changes_charge = patch.quantity.is_some()
            || patch.unit_price_minor.is_some()
            || patch.tax_rate_id.is_some();
        if changes_charge {
            let Some(mut charge) = line.charge else {
                return Err(InvoicingError::Invalid(
                    "a text line has no quantity, price or tax".into(),
                ));
            };
            let product_ids: Vec<Uuid> = line.product_id.into_iter().collect();
            let pricing = self
                .pricing_for(&mut editing.store, &invoice, &product_ids)
                .await?;
            let product = line.product_id.and_then(|id| pricing.products.get(&id));
            if let Some(quantity) = patch.quantity {
                charge.quantity = quantity;
            }
            if let Some(price) = patch.unit_price_minor {
                charge.unit_price_minor = match (price, product) {
                    (Some(price), _) => price,
                    // Cleared: the line resolves again, through its service
                    // when it has one.
                    (None, Some(product)) => {
                        let service_price = match line.recurring_service_id {
                            Some(service_id) => editing
                                .store
                                .customer_services(
                                    team_id,
                                    invoice.customer_id,
                                    limit(MAX_RECURRING_SERVICES),
                                )
                                .await?
                                .into_iter()
                                .find(|service| service.id == service_id)
                                .and_then(|service| service.price_override_minor),
                            None => None,
                        };
                        pricing.unit_price(product, None, service_price)
                    }
                    (None, None) => {
                        return Err(InvoicingError::Invalid(
                            "a line without a product needs a unit price".into(),
                        ));
                    }
                };
            }
            if let Some(rate) = patch.tax_rate_id {
                let (tax_rate_id, tax_basis_points) = pricing.tax(rate, product)?;
                charge.tax_rate_id = tax_rate_id;
                charge.tax_basis_points = tax_basis_points;
            }
            line.charge = Some(charge);
        }

        if line == original {
            return Ok(InvoiceWithLines {
                invoice: editing.invoice,
                lines: editing.before,
            });
        }
        if line.kind == LineKind::Recurring {
            line.hand_edited = true;
        }
        let after = editing
            .before
            .iter()
            .map(|existing| {
                if existing.id == line_id {
                    line.clone()
                } else {
                    existing.clone()
                }
            })
            .collect();
        self.finish(
            editing,
            after,
            actor,
            InvoiceEventKind::LineUpdated,
            Some(line_id),
        )
        .await
    }

    #[tracing::instrument(name = "invoicing.remove_line", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id, line_id = %line_id), err)]
    async fn remove_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        line_id: Uuid,
        row_version: i64,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let editing = self.edit(team.team_id(), invoice_id, row_version).await?;
        let line = editing
            .before
            .iter()
            .find(|line| line.id == line_id)
            .ok_or(InvoicingError::NotFound("line"))?;
        // Drafting would add it back; the service decides what is billed.
        if line.kind == LineKind::Recurring {
            return Err(InvoicingError::Conflict(
                "a recurring line follows its service: change, pause or end the service instead"
                    .into(),
            ));
        }
        let after = editing
            .before
            .iter()
            .filter(|line| line.id != line_id)
            .cloned()
            .collect();
        self.finish(
            editing,
            after,
            actor,
            InvoiceEventKind::LineRemoved,
            Some(line_id),
        )
        .await
    }

    #[tracing::instrument(name = "invoicing.reorder_lines", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id, count = line_ids.len()), err)]
    async fn reorder_lines(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        row_version: i64,
        line_ids: Vec<Uuid>,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let editing = self.edit(team.team_id(), invoice_id, row_version).await?;
        let named: HashSet<Uuid> = line_ids.iter().copied().collect();
        let stored: HashSet<Uuid> = editing.before.iter().map(|line| line.id).collect();
        if named.len() != line_ids.len() || named != stored {
            return Err(InvoicingError::Invalid(
                "the new order must name every line of the invoice once".into(),
            ));
        }
        let mut after: Vec<InvoiceLine> = line_ids
            .iter()
            .filter_map(|id| editing.before.iter().find(|line| line.id == *id).cloned())
            .collect();
        renumber(&mut after);
        self.finish(
            editing,
            after,
            actor,
            InvoiceEventKind::LinesReordered,
            None,
        )
        .await
    }

    #[tracing::instrument(name = "invoicing.reset_line", skip_all, fields(team_id = tracing::field::Empty, invoice_id = %invoice_id, line_id = %line_id), err)]
    async fn reset_line(
        &self,
        team: &InvoicingTeamReceipt,
        invoice_id: Uuid,
        line_id: Uuid,
        row_version: i64,
    ) -> Result<InvoiceWithLines, InvoicingError> {
        self.admit(team).await?;
        let actor = actor(team)?;
        let team_id = team.team_id();
        let mut editing = self.edit(team_id, invoice_id, row_version).await?;
        let invoice = editing.invoice.clone();
        let line = editing
            .before
            .iter()
            .find(|line| line.id == line_id)
            .cloned()
            .ok_or(InvoicingError::NotFound("line"))?;
        let (Some(service_id), Some(period)) = (line.recurring_service_id, line.period) else {
            return Err(InvoicingError::Invalid(
                "only a recurring line follows a service".into(),
            ));
        };
        let service = editing
            .store
            .customer_services(team_id, invoice.customer_id, limit(MAX_RECURRING_SERVICES))
            .await?
            .into_iter()
            .find(|service| service.id == service_id)
            .ok_or(InvoicingError::NotFound("recurring service"))?;
        let pricing = self
            .pricing_for(&mut editing.store, &invoice, &[service.product_id])
            .await?;
        // The period as the service bills it on this invoice's date, or the
        // line's own when the service has moved on.
        let billing = service
            .schedule()
            .period_due_on(invoice.issue_date)
            .filter(|due| due.start == period.start)
            .map_or_else(
                || {
                    period
                        .end
                        .succ_opt()
                        .map(|end| BillingPeriod {
                            start: period.start,
                            end,
                        })
                        .ok_or_else(|| InvoicingError::Invalid("the period is out of range".into()))
                },
                Ok,
            )?;
        let reset = pricing.follow_service(line, &service, billing)?;
        let after = editing
            .before
            .iter()
            .map(|existing| {
                if existing.id == line_id {
                    reset.clone()
                } else {
                    existing.clone()
                }
            })
            .collect();
        self.finish(
            editing,
            after,
            actor,
            InvoiceEventKind::LineReset,
            Some(line_id),
        )
        .await
    }
}

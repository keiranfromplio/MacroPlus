# Customer invoicing (the Billing section)

Status: proposed. Nothing here is implemented.

A team bills its own customers from Macro: recurring services, project work and
hardware on one monthly invoice, drafted a month ahead, approved and sent by a
person, emailed through Resend, mirrored to Xero for accounting and payment
status.

The section is labelled **Billing** in the app. In code it is `invoicing`
everywhere (crate, tables, feature folder, flag, i18n namespace), because
"billing" already means Macro's own subscription billing (`ai_billing`,
`stripe_inbox`, `features/settings/Billing.tsx`, `features/billing-lab`).

## Decisions already made

- A billing customer is a CRM company with a billing profile attached. There is
  no second customer list.
- Recurring services bill monthly, quarterly or annually, in arrears: the
  invoice dated 1 March covers February. Each lands on the customer's
  first-of-month invoice when its period ends. No automatic pro-rata.
- A recurring service can be marked bill in advance (licences, renewals). It
  then lands on the invoice dated the first day of the period it covers.
- Invoices are due on the 20th of the month they are issued in. The day is a
  team setting with a per-customer override.
- One combined invoice per customer per month, with one-off invoices possible.
  A customer with several sites still gets one invoice by default and can be
  switched to one invoice per site.
- Only team admins approve, send and void. Members with billing access prepare
  drafts.
- On touch devices the section is view, approve and send only. Editing is
  desktop.
- A stock shortfall warns at approval and never blocks it.
- Products cover services and physical items, with full stock control: stock on
  hand, locations, suppliers, purchase orders and serial numbers.
- Built for one deployment but scoped per team: one sending domain, one Xero
  organisation per team, one default currency and tax rate per team.
- Nothing is sent automatically. A person approves each invoice and a person
  sends it. Xero never emails the customer.
- Later, not in this plan's first phases: labour lines linked to tasks, and a
  time-tracking module that feeds them. The line model below leaves room.

## How an invoice moves

```mermaid
flowchart LR
    G[Daily job] -->|creates or tops up| D[Draft]
    U[Person adds project work, hardware, labour] --> D
    D -->|Approve| A[Approved]
    A -->|Send| S[Sent]
    A -->|push| X[(Xero)]
    X -->|payments| P[Part paid / Paid]
    S --> P
    D -->|Delete| Z[Gone]
    A -->|Void| V[Void]
    S -->|Void| V
```

| State | What is true | What a person can do |
| --- | --- | --- |
| Draft | No number. Lines and prices editable. Recurring lines follow their service until hand-edited. | Edit, add lines, delete, approve. |
| Approved | Number assigned, totals and customer details frozen, PDF rendered, stock taken, Xero push queued. | Preview, send, reopen (only if never sent and not paid), void. |
| Sent | Email accepted by Resend; delivery and bounce tracked. | Resend the email, void. |
| Part paid / Paid | Set only from Xero payments. | View. |
| Void | Stock returned, Xero invoice voided. | View. |

"Approve and send" is one button with a confirmation, and the Invoices tab has a
review queue for the first of the month with bulk approve and bulk send. Both
are still a person's click. The service refuses approve, send and void from an
agent session or a program, so no automation path can send an invoice.

Corrections after sending are a void and a new invoice in the first release.
Credit notes are a later phase.

## Drafting a month ahead

Each active customer with recurring services always has one open draft: the
draft dated the 1st of a month exists from the 1st of the month before. Because
billing is in arrears, that draft is open for exactly the month it covers. The
1 March draft opens on 1 February, collects February's project work and
hardware as they happen, and bills February's services. On 1 March it is
approved and sent, and the 1 April draft opens.

- A daily job, per team and per customer, makes sure that draft exists and holds
  one line for every recurring service due on its date. It runs every day, not
  only on the 1st, so a missed day heals itself.
- A service is due on an invoice date when that date is a whole number of its
  intervals (1, 3 or 12 months) after its start month. The line covers the
  interval that has just ended and shows that period. A service marked bill
  in advance uses the same dates but its line covers the interval about to
  start, so its first line is on the invoice dated its start month. Nothing is
  stored as "next run", so nothing can drift or be advanced twice.
- A unique key on (recurring service, period start) makes line creation safe to
  repeat. Two runs, or a run racing a person, produce one line.
- Adding, changing or ending a recurring service updates the open draft in the
  same transaction. The daily job is the safety net.
- A recurring line a person has edited stops following its service and is
  marked so in the editor, with "reset to service price". A recurring line is
  not removed by hand: pausing, ending or deleting the service removes it (an
  edited line stays until the service is deleted).
- A service that starts mid-month is counted from the 1st of the next month, so
  its first line covers its first full period. The part-month before that is a
  manual line.
- A service that ends has its final period billed on the 1st after its end
  date, then drops off. In arrears that can be before the period's own end (a
  quarter ended in its second month bills on the next 1st); the line's period
  stops at the end date and its price is not pro-rated. In advance, no period
  starting after the end date bills.
- Customers with no recurring services get no automatic draft. A person creates
  a one-off invoice with any date. One-off invoices sit outside the
  one-open-draft-per-date key, and only they change issue date or site after
  creation; a monthly draft changes only its due date.
- The job acts for no person, so it skips the per-person rollout flag and
  drafts only for teams that switched invoicing on in settings. A service
  change syncs only the current open draft (the next 1st), not older drafts
  still awaiting approval.
- A customer set to invoice per site gets one open draft per site instead. Each
  recurring service and each added line belongs to a site, and each site can
  have its own billing emails and address. For other customers a site is only a
  label on the line, grouped on the PDF.
- "Add to invoice" from anywhere (customer page, later a task) targets the
  customer's open draft, or offers to create one.

Dates use the team's configured time zone.

## Prices

The unit price of a line is the first of these that exists:

1. the price typed on the line,
2. the price set on the customer's recurring service,
3. the customer's own price for that product,
4. the product's default price.

Prices are stored exclusive of tax. Money is integer minor units (`BIGINT`
cents) with a three-letter currency on the invoice. Quantities are
`NUMERIC(12,3)`. Tax is a rate in basis points copied onto each line at
approval, rounded per line. CRM deal amounts are floats in the database engine;
invoices do not reuse that representation.

## Data model

Plain Postgres tables owned by the new crate, all carrying `team_id`. The
database engine (`databases`) is not used: invoice lines need exact money,
frozen snapshots and state-dependent locks, which is a different meaning from a
free-form table (CS-71).

| Table | Holds |
| --- | --- |
| `team_invoicing_settings` | Enabled, currency, time zone, default tax rate, number prefix and next number, due day of month (20), sender name and reply-to, template fields (logo, intro, footer, payment details), Xero holder user and tenant, default Xero account codes. |
| `invoicing_tax_rates` | Name, rate, Xero tax type. |
| `invoicing_customers` | One per CRM company: billing emails (to, cc), billing address, tax number, due-day override, invoice-per-site switch, status, Xero contact id. |
| `invoicing_customer_sites` | Customer, site name, address, optional billing emails. |
| `invoicing_products` | Kind (service, physical, labour), SKU, name, unit, default price, cost, tax rate, default interval, default bill-in-advance, stock-tracked, serialised, Xero account/item code, archived. |
| `invoicing_customer_prices` | Customer, product, price. |
| `invoicing_recurring_services` | Customer, optional site, product, description, quantity, price override, bill-in-advance flag, interval months, first billing date, end date, status. |
| `invoicing_invoices` | Customer, optional site (per-site customers), status, number, issue and due dates, currency, frozen totals, amount paid, frozen customer details, approver and times, PDF reference, Xero invoice id, row version. |
| `invoicing_invoice_lines` | Position, optional site, kind (recurring, product, labour, text), recurring service and period, product, description, quantity, unit price, tax, hand-edited flag, nullable task reference. |
| `invoicing_email_sends` | Invoice, recipients, Resend email id, status, who sent it. |
| `invoicing_outbox` | Pending Xero pushes and voids with attempts and last error. |
| `invoicing_events` | Audit trail: who drafted, edited, approved, sent, voided. |
| `invoicing_suppliers`, `invoicing_purchase_orders`, `invoicing_purchase_order_lines` | Purchasing. |
| `invoicing_stock_locations`, `invoicing_stock_movements`, `invoicing_stock_levels`, `invoicing_serial_numbers` | Stock. Movements are the ledger; levels are a cached sum updated in the same transaction. |

Invoice numbers are assigned at approval from the team's counter under a row
lock, so drafts never burn numbers and the sequence has no gaps from deleted
drafts.

CRM coupling to respect (see [`crates/crm/AGENTS.md`](../../crates/crm/AGENTS.md)):

- `invoicing_customers` names CRM companies, so mailbox removal needs its
  `AND NOT EXISTS` probe and a `move_owned_rows` entry, or removing a mailbox
  could delete a billed company.
- Company merges must carry the billing profile to the surviving company and
  refuse to merge two companies that both have one until a person picks.
- A company with invoices cannot be deleted, only archived.

## Backend

New crate `crates/invoicing`, hexagonal like `crates/crm`: `domain` (models,
ports, services), `inbound` (GraphQL, HTTP, queue worker, webhooks), `outbound`
(sqlx repos, Resend, Xero, PDF). The document storage service composes it, as it
does CRM.

- **API.** Typed GraphQL queries and mutations in a `graphql_invoicing` crate,
  following the newest feature precedent (projects). HTTP only where GraphQL
  does not fit: PDF download and the inbound webhook.
- **Access.** A per-member `invoicing_access` switch beside `crm_access`,
  team admins always in. Approve, send, void and settings need the team
  admin role. Every entry point mints a team
  receipt the way CRM does.
- **Flag.** `enable-invoicing`, checked on the backend (fail closed) and where
  the web feature mounts.
- **Daily job.** A daily schedule puts one message on a queue; the worker fans
  out one message per team, then per customer, so one bad customer cannot stall
  the rest. Same shape as the reminder dispatch queue in the document storage
  service stack.
- **Outbox.** Approval commits the invoice and an outbox row together. A worker
  drains the outbox to Xero with retries. Approval never waits on Xero.

### PDF

There is no invoice-style PDF generator in the repo. Add one in the crate behind
a `PdfRenderer` port. Recommended engine: Typst as a library with a checked-in
template, which gives real page layout (repeating headers, page totals) from
pure Rust. The alternative is `printpdf` with hand-placed text. Decide in the
spike after checking build time and licence policy (`deny.toml`).

The PDF is rendered once at approval and stored; the stored file is what is
emailed and what the app shows. It is never re-rendered from live data.

### Email through Resend

Nothing in the backend uses Resend today; system mail goes through SES, which
has no attachment path here. Add a Resend adapter behind an `InvoiceMailer`
port.

- `ResendApiUrl` in `crates/macro_service_urls`; `RESEND_API_KEY` and the
  webhook secret through `env_vars!`, Doppler and a `BootStubEnv` placeholder.
- The body is an Askama HTML template in the crate (as `crates/invite_email`
  does), filled from the invoice and the team's template fields. The PDF is
  attached.
- Each send carries an idempotency key of invoice id plus send attempt, so a
  retried request cannot email twice.
- Resend's delivery and bounce webhooks update `invoicing_email_sends`, using
  the verified-webhook pattern from `crates/agent_mailbox`. A bounce shows on
  the invoice and in the review queue.
- The app previews the exact HTML and PDF before sending.

Setup outside the code: verify the sending domain in Resend.

### Xero

Macro is the source of truth for invoices; Xero is the source of truth for
payments.

- **Connection.** Through `connectors::ApiConnectionsService`, the same route
  the importers use. Connections are per user, so settings records which
  member's Xero connection the team uses, and which Xero organisation.
- **Push on approval.** Upsert the contact, then create the invoice as an
  authorised sales invoice with Macro's number and "sent to contact" set, so
  Xero treats it as already sent. Macro never calls Xero's email endpoint.
- **Sites.** A per-site customer is still one Xero contact. Each site's
  invoice goes to that contact with the site name as the invoice reference.
- **Void** pushes a void.
- **Payments.** Poll invoices modified since the last check, every 15 minutes,
  and record amount paid and paid date. Xero webhooks need a Xero app the
  deployment owns, which the hosted connector does not provide; polling avoids
  that.
- **First connection.** Offer to match existing Xero contacts to CRM companies
  by name and tax number, and to import Xero items as products, so setup is not
  retyped.

Unverified and settled by the spike: that the connector proxy reaches the Xero
API with its required tenant header. If it does not, the fallback is a native
Xero OAuth connection owned by the deployment, which also unlocks webhooks.

### Stock

- A stock-tracked product has levels per location. Every change is a movement:
  receipt, sale, adjustment, transfer, return.
- Receiving a purchase order creates receipts and, for serialised products,
  serial number rows.
- Approving an invoice takes stock for its physical lines and marks chosen
  serials sold. Voiding or reopening returns them. Drafts reserve nothing but
  the editor shows available stock and warns on shortfall. Approval with a
  shortfall goes ahead after the warning and leaves the level negative until
  stock is received.
- Cost on the product updates from received purchase order lines, giving margin
  per line in the editor.

### Observability

One span per job round and per team within it; spans for approve, render, send,
Xero push and Xero poll, each with invoice id, team id and line count. No email
addresses, names or amounts in span fields.

## Web app

New feature `apps/web/src/features/invoicing`, laid out like `features/crm`
(`core`, `queries`, `primitives`, `components`, `views`, `context`), registered
in the feature-layer lint rules, strings in a new `invoicing` i18n namespace.

- **Navigation.** A Billing item in the sidebar and mobile dock, shown when the
  flag is on and the member has access. Route `billing`.
- **Tabs.** Customers, Invoices, Products, Stock (levels, purchase orders,
  suppliers), Settings.
- **Customer page.** Sub-tabs: Overview (billing details, balance, open draft),
  Sites, Recurring services, Invoices, Prices. A CRM company record gets a Billing tab
  that opens the same page, and "Set up billing" when it has none.
- **Invoice editor.** A purpose-built line table (product picker, quantity,
  price, tax, line total, drag to reorder), totals panel, activity trail,
  and PDF and email preview using the existing email renderer. Built from the
  shared `@ui` controls and `SidePanel`, not the database editor.
- **Review queue.** Invoices tab filtered to drafts due on the next issue date,
  with what changed since last month per customer.

On touch devices the section shows customers, invoices, products and stock
read-only, plus the review queue with preview, approve and send. Creating and
editing are desktop only, and the touch views say so instead of hiding the
data.

## Later phases the model allows for

- **Labour from tasks.** `invoicing_invoice_lines` already has a `labour` kind
  and a nullable task reference, and products have a `labour` kind for rates.
  The phase adds "Add to invoice" on a task and shows billed state on the task.
- **Time tracking.** A separate module records time entries against tasks.
  Unbilled entries for a customer roll into labour lines on the open draft, one
  line per task or per entry by choice, and are marked billed at approval.
- **Credit notes**, statements, overdue reminders, and agent tools (read
  customers and invoices, add lines to a draft; never approve or send).

## Delivery

Each step is one reviewable pull request stack and is usable on its own behind
the flag.

| Step | Contents |
| --- | --- |
| 0. Spikes | Xero through the connector proxy; PDF engine; Resend domain verified. |
| 1. Foundation | Crate, settings, access, flag, tax rates, products (catalogue only), customers on CRM companies, customer prices. Billing section with Customers, Products, Settings. |
| 2. Invoices | Recurring services, drafts, invoice editor, the daily job, one-off invoices. |
| 3. Approve and send | Numbering, frozen snapshots, PDF, previews, Resend send and delivery tracking, review queue. |
| 4. Xero | Contact and invoice push, void, payment polling, first-connection matching. |
| 5. Stock | Locations, levels, movements, suppliers, purchase orders, serials, approval hook. |
| 6. Follow-ons | CRM record tab polish, customer docs, agent tools, credit notes, then labour from tasks and time tracking. |

Stock is step 5 so invoicing reaches real use first; physical products can be
invoiced from step 2 without stock counts.

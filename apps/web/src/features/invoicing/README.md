# Billing (`invoicing`)

Customer invoicing UI, behind the `enable-invoicing` flag. "Billing" is only
the label: `invoicing` is the code name, because "billing" already means the
app's own subscription billing. Design: `docs/design/customer-invoicing.md`.

Layers follow `docs/architecture/frontend-features.md`. Money is integer minor
units; `core/money.ts` is the one place amounts are parsed and formatted, and
prices are tax-exclusive.

## Gotchas

- `invoicing-adapter.ts` is the single production seam; it builds
  `queries/graphql-api.ts`, the one place the feature's types meet the
  GraphQL schema (company-keyed customers, CRM company names, keyset pages).
  Do not add a fallback.
- `queries/graphql-invoices-api.ts` maps recurring services and invoices
  (step 2) to the schema; `context/invoices-api.ts` is the contract and
  `tests/in-memory-invoices-api.ts` its in-memory twin. It reconciles the two
  shapes, not the UI: events arrive newest first and are reversed, a line
  move sends the whole order (`reorderInvoicingInvoiceLines`), services are
  read per customer, a line's service price is derived (service override,
  else customer price, else product price), and invoices have no number yet.
- The server refuses removing a recurring line (`CONFLICT`), changing a
  saved service's product, and a scheduled draft's issue date or site; the
  UI disables those with a hint. A line's empty tax means the product's or
  team's default, not no tax.
- Customer search is the service's `search` argument (CRM company name or
  domain, needs CRM access), debounced; the Invoices customer filter lists
  only companies with a billing profile, through the same search.
- An invoice opened from a customer's Invoices sub-tab lives under the
  customer route (`billingCustomerInvoiceRoute`) and closes back to it.
- Billing is gated on the settings `enabled` flag in the UI (the service does
  not gate customers or products). Turning it on needs a currency and a time
  zone saved; the service's refusal is shown beside the switch.
- Product search is the service's `search` argument, debounced; never filter
  products by text on the loaded pages.
- Invoice edits go to the service one at a time against the version the last
  one returned. A `CONFLICT` drops the queued edits, reloads the invoice and
  says so; nothing is overwritten.
- Next-due dates and invoice totals are computed in `core/` (`recurring.ts`,
  `invoices.ts`); totals round tax per line, half away from zero.
- Lists live in TanStack queries. A write patches them from its reply and
  reads a list again only for a create, whose place only the server knows
  (FE-58).
- `tests/in-memory-invoicing-api.ts` is for unit tests and a browser fixture
  only; `architecture.test.ts` keeps it out of production imports.
- Touch devices get the read-only `views/mobile` views; the single
  `isTouchDevice()` switch is in `invoicing.tsx`. Editing is desktop-only.
- Settings writes are admin-only. The UI mirrors the service's rule; it does
  not enforce it.

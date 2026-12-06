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
- `queries/graphql-invoices-api.ts` is the unwired seam for recurring services
  and invoices (step 2): every method answers `UNAVAILABLE` until the service
  has them. Wire it there only; `context/invoices-api.ts` is the contract and
  `tests/in-memory-invoices-api.ts` the in-memory twin.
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

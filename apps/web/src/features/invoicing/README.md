# Billing (`invoicing`)

Customer invoicing UI, behind the `enable-invoicing` flag. "Billing" is only
the label: `invoicing` is the code name, because "billing" already means the
app's own subscription billing. Design: `docs/design/customer-invoicing.md`.

Layers follow `docs/architecture/frontend-features.md`. Money is integer minor
units; `core/money.ts` is the one place amounts are parsed and formatted, and
prices are tax-exclusive.

## Gotchas

- `invoicing-adapter.ts` is the single production seam. Its `InvoicingApi`
  methods are the only unimplemented part: each is marked `WIRE GRAPHQL` and
  fails with `UNAVAILABLE` until wired. Do not add a fallback.
- `tests/in-memory-invoicing-api.ts` is for unit tests and a browser fixture
  only; `architecture.test.ts` keeps it out of production imports.
- Touch devices get the read-only `views/mobile` views; the single
  `isTouchDevice()` switch is in `invoicing.tsx`. Editing is desktop-only.
- Settings writes are admin-only. The UI mirrors the service's rule; it does
  not enforce it.

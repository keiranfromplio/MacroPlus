# invoicing

Customer invoicing (the "Billing" section): team settings, tax rates, the
product catalogue, billing profiles for CRM companies with their sites and
own prices, recurring services, draft invoices and the daily drafting job
(`inbound/drafting_worker`, queue `InvoicingDraftingQueue`). Design:
`docs/design/customer-invoicing.md`.

## Scope

- Owns: every `invoicing_*` table and `team_invoicing_settings`. GraphQL
  lives in `crates/graphql_invoicing`.
- Reads `team_user.invoicing_access`; `crates/teams` writes it, as it does
  `crm_access`, through the `MemberAccessWriter` port (CS-27).
- Not here: company names, contacts and merges → `crates/crm`. Customer
  search by company name goes through the `CompanyNameSearch` port, which
  DSS implements over CRM's company search under CRM's access rule.

## Gotchas

- A billing profile names a CRM company. CRM keeps that working: mailbox
  removal keeps a billed company (`qualify.sql`), a merge moves the profile
  to the company that stays and is blocked when two have one
  (`MergeBlock::BillingProfiles`), and the foreign key refuses any other
  delete. A new table naming companies needs the same three.
- Money is `i64` minor units and tax is basis points; never floats.
- `enable-invoicing` fails closed: every person-facing use case checks the
  rollout port.
- Every query is scoped by `team_id`; foreign keys between invoicing tables
  include it, so a row can never name another team's.
- Invoice changes go through one `InvoiceStore` transaction: lock the customer
  (drafting) or invoice (edits), decide in the pure `domain::drafting`
  planner, write, commit. Every edit checks `row_version` and writes an
  `invoicing_events` row. When a service is due is `domain::schedule` only.
- Lines, services and invoices hold plain (no-cascade) keys to products,
  sites and tax rates, so those can't be hard-deleted once used; the repo
  maps the violation to `Conflict` ("archive it instead").
- The drafting job skips the rollout port (it acts for no person) and only
  drafts for teams with `settings.enabled`.
- Production Postgres is 14: no `NULLS NOT DISTINCT`; use a `COALESCE`
  expression index, as the open-draft key does.
- Refresh `.sqlx` for this crate only: touch `src`, then
  `SQLX_OFFLINE_DIR=$PWD/.sqlx cargo check -p invoicing` with `DATABASE_URL`
  set (never `--workspace` or `--tests`).

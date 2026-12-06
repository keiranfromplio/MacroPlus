# invoicing

Customer invoicing (the "Billing" section): team settings, tax rates, the
product catalogue, billing profiles for CRM companies with their sites and
own prices. Design: `docs/design/customer-invoicing.md`.

## Scope

- Owns: every `invoicing_*` table, `team_invoicing_settings` and
  `team_user.invoicing_access`. GraphQL lives in `crates/graphql_invoicing`.
- Not here: company names, contacts and merges → `crates/crm`.

## Gotchas

- A billing profile names a CRM company. CRM keeps that working: mailbox
  removal keeps a billed company (`qualify.sql`), a merge moves the profile
  to the company that stays and is blocked when two have one
  (`MergeBlock::BillingProfiles`), and the foreign key refuses any other
  delete. A new table naming companies needs the same three.
- Money is `i64` minor units and tax is basis points; never floats.
- `enable-invoicing` fails closed: every use case checks the rollout port.
- Every query is scoped by `team_id`; foreign keys between invoicing tables
  include it, so a row can never name another team's.

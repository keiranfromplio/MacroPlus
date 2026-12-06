# Taking updates from upstream

This repository is a fork of `macro-inc/macro` that adds features of its own
(customer invoicing, single-host deployment). Upstream moves quickly: in the
first day after the fork point it gained 191 commits. This page is how the fork
stays current without losing its own work.

## Branches

| Branch | Holds | Rule |
| --- | --- | --- |
| `main` | Upstream, unchanged | Only ever fast-forwarded to upstream `main`. Never commit to it. |
| `development` | Upstream plus this fork's work | Receives feature pull requests and merges from `main`. |
| feature branches | One change each | Branch from `development`, merge back by pull request. |

Never rebase or squash `development` onto upstream. Merge, so that conflict
resolutions are recorded once and not repeated.

## Writing code that merges cleanly

- Put new code in new files: a new crate, a new feature folder, a new
  migration. A new file never conflicts.
- Change an upstream file only to register something (a route, a navigation
  entry, a service hookup). Keep it to a few added lines and put them beside
  the sibling they copy.
- When a change to upstream logic is unavoidable, cover it with a test that
  fails if upstream later breaks the behaviour, and list the file below.
- Never reformat, rename or reorder upstream code.
- Never edit generated files by hand. Regenerate them (see below).
- A fix that is not specific to this fork is better offered upstream. Once
  accepted it stops being a merge cost.

## Files where this fork changes upstream logic

These are the likely conflict sites. Keep the list current.

| File | Why it is changed |
| --- | --- |
| `crates/crm/src/domain/record_merge*`, `crates/crm/src/outbound/record_merge.rs` | A merge carries a billing profile to the surviving company and is refused when both have one. |
| `crates/crm/src/outbound/companies_repo/mailbox_removal/qualify.sql` | Mailbox removal keeps a company that has a billing profile. |
| `crates/teams/src/domain/crm_member_access.rs`, `crates/teams/src/outbound/team_repo.rs` | The per-member invoicing access switch, beside the CRM one. |
| `apps/web/src/routes/`, `apps/web/src/components/app/` sidebars and mobile dock | Billing route and navigation entries. |
| `services/document_storage_service/src/server.rs`, `src/api/`, `src/outbound/mod.rs`, `Cargo.toml` | Invoicing composition, and its customer search over CRM's company search (`src/outbound/invoicing_company_search.rs`). |
| `apps/web/src/lib/queries/mutation-coverage.test.ts` | Cache policies for the invoicing mutations. |

## Update routine

Do this weekly, or before starting a large piece of work. Small, frequent
merges conflict less.

```sh
git remote add upstream https://github.com/macro-inc/macro   # once per clone
git fetch upstream main

# 1. main follows upstream exactly
git push origin upstream/main:main

# 2. merge into development on a branch, by pull request
git switch -c update/upstream-<date> origin/development
git merge upstream/main
```

A trial merge shows the conflicts without touching the working tree:

```sh
git merge-tree --write-tree --name-only origin/development upstream/main
```

Then, on the update branch:

1. **Resolve conflicts.** For a registration site, keep upstream's version and
   re-add this fork's lines. For a file in the table above, read upstream's
   change before choosing.
2. **Regenerate, never hand-merge:** `static_assets/schema.graphql`, the
   `.sqlx` query cache (per crate, see the crate's `AGENTS.md`), the generated
   GraphQL and API clients under `apps/web/src/lib/service-clients`, and
   `Cargo.lock`.
3. **Check migrations.** Upstream migrations arrive with timestamps that may be
   earlier than this fork's. Confirm the migration tool applies them to a
   database that already has the fork's later ones before running against real
   data. Read each upstream migration that touches `team_user`,
   `crm_companies` or any `invoicing_` table.
4. **Run the checks:** the invoicing, teams and CRM merge and mailbox-removal
   tests; the web type-check and the invoicing unit tests; `just check`.
5. **Open the pull request** into `development`. Deploy only after it merges.

## When an update is risky

Hold the update and read the upstream change first when it touches CRM record
merges, mailbox removal, team membership, the navigation structure, or the
configuration and service URL code the deployment depends on.

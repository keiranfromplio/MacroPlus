# Single-host deployment (one team, AWS New Zealand)

Status: proposed. Nothing is deployed and the code changes in
[Work before the first deploy](#work-before-the-first-deploy) are not written.
This document is the target and the order of work, not a runbook that can be
followed today. It becomes a runbook in `docs/runbooks/` once the first deploy
has been done from it.

Everything here comes from reading the repository, not from a running
deployment. Items marked **unverified** must be checked before relying on them.

## Goal

Run the product for one team at the lowest reasonable cost, with all customer
data stored in New Zealand.

- In scope: sign-in, the web app, email (Microsoft 365 and Gmail mailboxes),
  CRM, documents and files, search, calendar, notifications, and the Billing
  section ([customer invoicing](customer-invoicing.md)).
- Out of scope for now: agents, agent computers, calls, WhatsApp, the public
  MCP server, preview environments, the marketing site.
- Accepted trade-off: one server is a single point of failure. An outage lasts
  until the server is restored. Backups bound data loss, not downtime.

The existing Pulumi stacks in `infra/` are not used. They are written for one
specific AWS account in `us-east-1` (literal network IDs, certificate and key
ARNs, more than 300 region references) and size the system for many teams, with
a managed Kafka cluster and a multi-node search domain as the main costs.

## Shape

The local development stack already runs the whole product on one machine
behind one origin. The deployment is that layout with production parts swapped
in.

```
                    Cloudflare (DNS, TLS, sync worker)
                               │
                    app.example.com (one origin)
                               │
        ┌──────────────────────┴───────────────────────┐
        │  EC2 instance, AWS Asia Pacific (New Zealand) │
        │                                               │
        │  Caddy ── path routes ──► Rust services       │
        │   /auth  /dss  /connection-gateway  /email …  │
        │                                               │
        │  Postgres   Redis   Kafka   OpenSearch        │
        │  FusionAuth (+ its database)   lexical service│
        │  email workers   scheduled jobs (cron)        │
        └───────┬───────────────────────────────────────┘
                │ IAM role
     S3 · SQS · DynamoDB · KMS  (same region)
```

| Piece | Local stack uses | Deployment uses |
| --- | --- | --- |
| Front door | Caddy with a development certificate | Caddy on the host behind a Cloudflare Tunnel; Cloudflare terminates TLS |
| Rust services | Debug build, one image with about a dozen binaries | The same bundle built in release mode |
| Postgres, Redis, Kafka, OpenSearch | Containers from `docker/docker-compose-databases.yml` | The same containers on an encrypted data volume |
| FusionAuth | Official image, configured by a generated kickstart | The same, with a deployment kickstart |
| S3, SQS, DynamoDB, KMS | LocalStack | The real services in the New Zealand region |
| System email | Mailpit over unauthenticated SMTP | Resend, the same provider the Billing emails use |
| Scheduled jobs | Not run | Timers on the host (see below) |
| Sync service | Local worker runtime | Cloudflare Worker with Durable Objects |
| Config | Doppler, or stub values | A root-only environment file on the host |
| Mail provider emulators | Google and Microsoft emulators | Real OAuth app registrations |

## Accounts and prerequisites

- An AWS account with the Asia Pacific (New Zealand) region, `ap-southeast-6`,
  enabled. It is an opt-in region.
- A Cloudflare account holding the DNS zone for the app's domain.
- A Microsoft Entra app registration (mail and calendar delegated scopes), and
  a Google Cloud OAuth client plus a Pub/Sub topic if Gmail mailboxes are used.
- A container registry (Amazon ECR in the same region).
- Keys for the third-party services whose config is required at startup. Some
  can be placeholder values for features that are out of scope; which ones is
  settled while building the config list.

## Work before the first deploy

These are code or build changes. Each is a normal pull request.

1. **AWS region from config.** `crates/macro_aws_config/src/lib.rs` sets
   `us-east-1` on both its local and non-local paths and ignores `AWS_REGION`.
   Every S3, SQS, DynamoDB and KMS client would sign for the wrong region. Read
   the region from the environment. A few other places default to `us-east-1`
   and need the same treatment.
2. **Web app hosts from build config.** `apps/web` compiles in the hosted
   development and production hostnames (`servers.ts`), the sign-out URLs and
   the sync worker hosts. The single-origin mode used by the local stack
   (`VITE_LOCAL_BACKEND_ORIGIN=same-origin`) routes everything through path
   prefixes, but depends on development-mode flags. Add a production build mode
   that takes the origin and the sync host from build variables.
3. **Service URL overrides.** With `ENVIRONMENT=prod`, service URLs default to
   the original operator's hostnames; with `ENVIRONMENT=local` they default to
   `localhost`. Every in-network URL needs its `OVERRIDE_<NAME>` variable set
   (the local stack sets about twenty). Decide which environment value the
   deployment runs under, because it also controls whether secrets are read
   from AWS Secrets Manager and whether CloudFront signing is used.
   **Unverified:** that running as `local` has no development-only behaviour
   that is unsafe in production (relaxed rate limits, returned login codes).
   If it has, add a third environment value.
4. **Release image.** The multi-binary image target in `docker/Dockerfile.dev`
   is a debug build. Add a release target and a build job that pushes it to the
   registry. Build off the server; the Rust workspace is too heavy to compile
   on it.
5. **Scheduled jobs off Lambda.** Email refresh (hourly, also renews Microsoft
   mailbox subscriptions), scheduled send (every minute), bounce handling and
   file cleanup are AWS Lambda binaries triggered by schedules. The two email
   ones only read Postgres and put messages on a queue; the workers already on
   the host do the rest. Give each a plain entry point and run it from a
   systemd timer on the host. Jobs that are only "put this message on a queue
   every day" (CRM cleanup, the Billing daily job) are a timer that sends the
   message. No job runner or outside scheduling service is added: the queues
   already give retries, and a Lambda would need a network path to Postgres on
   the host.
6. **System email through Resend.** Login codes, invites and notifications go
   through SES today, and the only other path is unauthenticated SMTP for
   local development. Add a Resend sender behind the existing email ports in
   the notification and authentication services, sharing the client the
   invoicing module adds. SES bounce handling is then replaced by Resend's
   webhooks.
7. **Deployment tooling.** A compose file for the host (the local stack
   generates its own under `tooling/xtask/crates/xtask_local`), a Caddy config
   with the same path routes, a FusionAuth kickstart for the real domain, and a
   script that creates the AWS resources. The local provisioning command
   (`cargo x localstack-provision`) creates the same queues, buckets and tables
   in LocalStack and is the list to copy.
8. **Config manifest.** There is no minimal list of required settings. Build
   one from the per-service config structs and the local stack's environment
   (roughly 80 to 150 keys), marking each as real, generated, or placeholder.

The main API service refuses to start without a reachable OpenSearch and
requires Kafka in its config, so neither can be left out without further code
changes. They run on the host.

## AWS setup

All in `ap-southeast-6`. **Unverified:** that each service below is available
there. Check the AWS Services by Region list first. If one is missing, use
Sydney for that piece only if it holds no personal data; the database, email
storage and file storage must stay in New Zealand.

- **Network.** One VPC with a public subnet. The instance has a public address
  for outbound traffic only (Cloudflare, mail providers, AWS APIs), which
  avoids the cost of a NAT gateway. Nothing connects in.
- **Compute.** One server. A Graviton instance with at least 16 GB of memory (32 GB is
  safer: Postgres, OpenSearch, Kafka, FusionAuth and about twelve services).
  **Unverified:** which instance families the region offers.
- **Storage.** A separate encrypted EBS volume for all container data, so the
  instance can be replaced without losing it.
- **S3.** The document, attachment, upload and static-file buckets, with
  object-created notifications to the upload queue.
- **SQS.** About thirty queues, mostly for email, uploads, contacts and
  notifications.
- **DynamoDB.** The connection and static-file tables, on-demand billing.
- **KMS.** Keys for stored mailbox tokens and credentials.
- **IAM.** One instance role limited to those resources. No access keys on the
  host.
- **Security group.** No inbound rules. Administration is through Session
  Manager, not SSH.

## Cloudflare setup

- A Cloudflare Tunnel from the host to the app's hostname. The tunnel
  connector runs on the host beside Caddy and connects out; Cloudflare
  terminates TLS. The local tooling already has tunnel support to start from.
  **Unverified:** that large uploads go straight to S3 and not through the
  tunnel, where Cloudflare limits request size.
- The sync service deployed as a Worker with Durable Objects on its own
  hostname. Document collaboration depends on it. **Unverified:** where its
  Durable Object data is stored; if data location must be New Zealand for
  document content, check Cloudflare's jurisdiction options.
- Public routes that mail providers call must bypass any access rules: the
  Gmail push endpoint and the Microsoft mailbox notification endpoint under
  the email service's path.

## Mail provider setup

- **Microsoft 365.** Redirect URIs on the Entra app for the app origin. Mailbox
  change notifications are subscriptions that call a public HTTPS URL on the
  email service and expire, so the hourly refresh job must be running.
- **Gmail.** A Pub/Sub push subscription to the email service's webhook, which
  verifies Google's signed token.
- **Outbound email.** System email and Billing emails both go through Resend
  and need the sending domain verified there.

## First deploy

1. Create the AWS resources and the instance. Attach and mount the data volume.
2. Install Docker. Place the compose file, the Caddy config and the
   environment file (root-only).
3. Start the data stores. Create the two databases (app and FusionAuth).
4. Run the database migrations from `crates/macro_db_client/migrations`.
5. Start FusionAuth with the kickstart. Confirm the tenant, application and
   identity providers exist.
6. Create the Kafka topics and the OpenSearch indices the services expect.
7. Deploy the sync Worker.
8. Start the services and workers. Confirm each reports healthy.
9. Build the web app for the origin and serve it from Caddy.
10. Install the timers for the scheduled jobs.
11. Point DNS at the host.

## Checks after deploy

- Sign in with a code and with Microsoft.
- Connect a mailbox; a new message arrives without a manual refresh; send one.
- Create and edit a document in two browsers at once.
- Upload a file and open it.
- A CRM company appears from email; search finds it.
- A Billing customer and product can be created (flag on for the team).
- Restart the instance; everything comes back without manual steps.

## Backups and recovery

- **Postgres:** nightly dump plus continuous WAL archiving to a versioned S3
  bucket. This is the data that cannot be rebuilt.
- **Data volume:** daily EBS snapshots.
- **S3 buckets:** versioning on.
- **OpenSearch and Kafka:** not backed up; search is re-indexed from Postgres
  and S3. **Unverified:** that a full re-index command exists and that no
  Kafka topic holds data that exists nowhere else.
- **Restore drill:** restore to a fresh instance once before going live, and
  record how long it takes. That time is the outage a server failure costs.

## Updating

Build the release image for a commit, push it, run new migrations, restart the
services. Migrations in this repository are written to be compatible with the
previously deployed code, so migrate first. Keep the previous image tag to roll
back.

## Cost

Rough order of magnitude only, from the assessment, not from a quote: about
USD 150 to 400 a month for the single-host layout. The instance is most of it.
S3, SQS, DynamoDB and KMS are small at one-team volume. The alternatives
considered were the full existing stacks in the same region (about USD 800 to
1,500, with far more porting work) and a platform host without a New Zealand
region (which still needed AWS for queues and storage).

## Decided

- One server.
- Resend for system email as well as Billing emails.
- Scheduled jobs run from timers on the host.
- The host is reached only through a Cloudflare Tunnel, with no inbound port
  open.

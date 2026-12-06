# Hosting step by step: with AWS, and without

Status: proposed. Nothing is deployed. The steps marked **Code** are changes
that have not been written yet, so this is an ordered checklist to work
through, not a runbook that can be run end to end today.

Background and the reasons behind the layout are in
[single-host deployment](single-host-deployment.md). Everything here comes from
reading the repository; items marked **unverified** have not been tested.

## The two options

Both run the whole product on one Linux server behind a Cloudflare Tunnel. They
differ only in where four things live: file storage, queues, a small key-value
database, and encryption keys. The code calls AWS for all four.

| | Option A: AWS for the four services | Option B: no AWS |
| --- | --- | --- |
| File storage | Amazon S3 | MinIO on the server |
| Queues (about 25) | Amazon SQS | ElasticMQ on the server |
| Key-value tables (3) | Amazon DynamoDB | A DynamoDB-compatible server, or moved into Postgres |
| Encryption keys | AWS KMS | A master key held on the server |
| Extra code work | Small (one change) | Large (six changes, one of them a spike that can fail) |
| How proven | The code is written for it | Not proven; no test in the repository runs against these stand-ins |
| Accounts needed | AWS, Cloudflare | Cloudflare only |
| Server location | Anywhere; AWS Auckland if you want it all in one place | Any New Zealand host, or your own hardware |
| Monthly cost, rough | USD 10–25 for the four services, plus the server | The server only |
| Extra to operate | Nothing | Four more data stores to back up and upgrade |

Who does each step: **You** (needs your accounts or a decision), **Code** (a
pull request), **Ops** (commands on the server or in an account console).

## Part 1: Decisions and accounts (both options)

1. **You.** Choose Option A or B. If unsure, do step B1 (the spike) first; it
   tells you whether B is viable before anything else is built.
2. **You.** Choose where the server runs and get one Linux machine with at
   least 16 GB of memory (32 GB is safer), a separate data disk, and outbound
   internet. No inbound ports are needed.
3. **You.** Choose two hostnames on a domain whose DNS is in Cloudflare: one for
   the app, one for document collaboration. Option B needs a third, for files.
4. **You.** Confirm the Cloudflare plan allows Tunnels and Workers with Durable
   Objects.
5. **You.** Verify the sending domain in Resend (DNS records).
6. **You.** Decide whether converting Word and PowerPoint files to PDF is
   needed. It depends on an AWS Lambda function today and adds work under
   either option.
7. **You.** Collect the third-party keys the services require at startup (AI
   model providers and others). The list comes out of step C8.

## Part 2: Code changes needed under both options

Each is a pull request into `development`.

- **C1. A self-hosted environment mode.** Today the choices are local,
  development and production. Production points at the original operator's
  hostnames and reads secrets from AWS Secrets Manager. Local turns on
  development behaviour: relaxed rate limits, login codes returned in
  responses, and local-only feature rollouts (including one for invoicing).
  Add a mode that is production-safe and reads plain environment variables.
- **C2. Web app hosts from build settings.** The web app has the hosted
  hostnames, the sign-out addresses and the collaboration worker's hosts
  compiled in. Take them from build variables.
- **C3. Service addresses.** Set the `OVERRIDE_<NAME>` variable for every
  in-network service URL (about twenty), and add them to the compose file.
- **C4. Release image.** A release-mode image holding all the service binaries,
  built off the server and pushed to a registry (Amazon ECR for Option A,
  GitHub Container Registry for Option B).
- **C5. Scheduled jobs as timers.** About six jobs are AWS Lambda programs
  (email refresh, scheduled send, deleted-item cleanup, bounce handling and
  others), and the reminder and calendar sweeps expect a tick every minute.
  Give each a plain entry point and a systemd timer. Add the daily invoicing
  drafting tick the same way.
- **C6. System email through Resend.** Login codes, invites and notifications
  use Amazon SES today. Add a Resend sender behind the existing email ports and
  handle bounces from Resend's webhooks.
- **C7. Monitoring and mobile push stubs.** Two services publish metrics to
  Amazon CloudWatch at startup, and the notification service builds an Amazon
  SNS client for mobile push. Give both a no-op path.
- **C8. Config manifest.** Produce the list of every required setting (roughly
  80 to 150) from the service config code, marked real, generated or
  placeholder.
- **C9. Deployment files.** A compose file for the server, a Caddy config with
  the path routes the local stack uses, a FusionAuth kickstart for the real
  hostname, the systemd timers, and a provisioning script for the option
  chosen.

## Part 3A: Option A — AWS for the four services

- **A1. You.** Get a working AWS account. If the existing one cannot be
  recovered, open a new one; nothing depends on the old account.
- **A2. You.** Choose the region. For data in New Zealand use Asia Pacific (New
  Zealand), `ap-southeast-6`, and enable it (it is off by default).
  **Unverified:** that S3, SQS, DynamoDB and KMS are all available there; check
  AWS's Services by Region page.
- **A3. Code.** Read the AWS region from the environment. It is fixed to
  `us-east-1` in `crates/macro_aws_config` and a few other places.
- **A4. Ops.** Create, with the provisioning script from C9:
  - the five required S3 buckets (documents, email attachments, document
    uploads, static files, bulk upload staging), with CORS for the app
    hostname and versioning on;
  - about 25 SQS queues, two of them FIFO, with the visibility timeouts and
    delays the local provisioning uses;
  - the S3 notifications that put a message on a queue when a file is
    uploaded;
  - three DynamoDB tables (connection gateway, static file metadata, bulk
    upload) with their indexes, on-demand billing;
  - two KMS keys (Microsoft mailbox tokens, IMAP credentials).
- **A5. Ops.** Give the server access limited to exactly those resources: an
  instance role if the server is on AWS, otherwise an IAM user with an access
  key stored in the server's environment file.
- **A6. You.** Set a budget alert.
- **A7. Decide.** Documents are served to browsers through Amazon CloudFront
  signed links in production. Either create a CloudFront distribution in front
  of the buckets, or change the code to serve signed S3 links directly (a
  small change, shared with B3).

## Part 3B: Option B — no AWS

- **B1. Code (spike, do first).** Run the email, upload and document flows
  against ElasticMQ, MinIO and a DynamoDB-compatible server, and record what
  breaks. The features that must work: FIFO queues with group and
  de-duplication ids, delayed messages, visibility changes, batch sends and
  message attributes; presigned uploads with a required SHA-256 checksum
  header; conditional writes, transactions and secondary indexes. If queues
  fail here, stop: queue code is spread across about 80 files with no common
  seam, and replacing it is a rewrite.
- **B2. Code.** Separate endpoints and real credentials per service. Today one
  development setting points every AWS client at a single address with test
  credentials. **Unverified:** that the AWS SDK's own per-service endpoint
  variables are enough.
- **B3. Code.** Split the development-only AWS switch into separate settings.
  With it on, file deletes, copies and snapshots silently do nothing, and
  document links are unsigned. Each must work for real against MinIO: real
  deletes and copies, and signed (or otherwise access-checked) download links.
- **B4. Code.** Sign upload links for the public files hostname. Browsers
  upload straight to file storage, and the signature covers the hostname, so
  storage needs its own hostname through the tunnel.
- **B5. Code.** Upload notifications. MinIO cannot put a message on an
  SQS-style queue (**unverified**); add a small receiver that takes MinIO's
  webhook and enqueues the same message the upload finalizer and the static
  file service already read.
- **B6. Code.** Local encryption keys. Replace the two KMS uses with a master
  key held on the server, keeping the stored format. The repository rule that
  says "AWS KMS only" has to be amended. Back the master key up separately:
  losing it loses every stored mailbox credential.
- **B7. Code or Ops.** The three key-value tables: run a DynamoDB-compatible
  server if B1 showed it works, or move the tables into Postgres (about 1,700
  lines of storage code).
- **B8. Ops.** Add MinIO, ElasticMQ and the table store to the compose file,
  each with its data on the data disk. Add the files hostname to the tunnel.
- **B9. Ops.** Create the buckets, queues and tables with the provisioning
  script pointed at the local services.

## Part 4: Server setup (both options)

1. **Ops.** Install Docker. Mount the data disk. Turn on disk encryption.
2. **Ops.** Place the compose file, Caddy config, timers and a root-only
   environment file built from the manifest (C8).
3. **Ops.** Start the data stores: Postgres, Redis, Kafka, OpenSearch (and the
   Option B stores). The main API service will not start without OpenSearch
   and Kafka.
4. **Ops.** Create the two databases (app and FusionAuth) and run the
   migrations in `crates/macro_db_client/migrations`.
5. **Ops.** Start FusionAuth with the kickstart. Confirm the tenant,
   application and identity providers exist.
6. **Ops.** Create the Kafka topics and OpenSearch indices the services expect.

## Part 5: Cloudflare (both options)

1. **Ops.** Create the tunnel and run its connector on the server beside
   Caddy. Route the app hostname to Caddy (and the files hostname to MinIO for
   Option B).
2. **Ops.** Deploy the sync service as a Worker with Durable Objects on the
   collaboration hostname.
3. **Ops.** Make sure nothing blocks the addresses mail providers call: the
   Gmail push endpoint and the Microsoft mailbox notification endpoint.
4. **Check.** Cloudflare limits the size of a request through the tunnel. Under
   Option A uploads go straight to S3. Under Option B they go through the
   tunnel to MinIO, so large files are capped by the plan's limit.

## Part 6: Mail providers (both options)

1. **You.** Microsoft Entra app registration with mail and calendar delegated
   permissions and the redirect address for the app hostname. Put the client
   id, secret and tenant id in the environment file.
2. **You.** Only if Gmail mailboxes are used: a Google Cloud OAuth client and a
   Pub/Sub push subscription to the email webhook. This is a Google Cloud
   dependency under either option.
3. **Ops.** Confirm the hourly email refresh timer is running; it renews the
   Microsoft notification subscriptions before they expire.

## Part 7: First start

1. Pull the release image and start the services and workers.
2. Confirm each service reports healthy.
3. Build the web app for the hostnames and serve it from Caddy.
4. Enable the timers.
5. Create the first team and admin, then turn Billing on in its settings.

## Part 8: Checks before relying on it

- Sign in with an emailed code and with Microsoft.
- Connect a mailbox; a new message arrives without refreshing; send one.
- Edit one document in two browsers at once.
- Upload a file, open it, delete it, and confirm it is gone from storage.
- A CRM company appears from email, and search finds it.
- Create a Billing customer, a recurring service and a draft invoice; the daily
  timer creates next month's draft.
- Restart the server; everything returns without manual steps.
- Restore the backups to a fresh machine once, and record how long it takes.

## Part 9: Keeping it running (both options)

- **Backups.** Postgres: nightly dump plus continuous archiving, kept off the
  server. File storage: S3 versioning (A) or a nightly copy of the MinIO data
  off the server (B). Option B also backs up the queue and table stores and
  the master key. Search is rebuilt, not backed up (**unverified** that a full
  re-index command exists).
- **Updates.** Follow [taking updates from upstream](../development/upstream-updates.md),
  build a new image, run new migrations, restart. Keep the previous image to
  roll back.

## Order of work

1. Part 1 decisions.
2. Option B only: the spike (B1), since it can end the option.
3. Part 2 code changes, C1 first because the others depend on the mode.
4. Part 3A or 3B.
5. Parts 4 to 7 on the server.
6. Part 8 checks, then use.

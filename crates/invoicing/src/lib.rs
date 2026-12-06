#![deny(missing_docs)]
//! Customer invoicing (the Billing section): team settings, tax rates, the
//! product catalogue, billing profiles on CRM companies, their sites and
//! customer prices, recurring services, draft invoices and the daily
//! drafting job. See `docs/design/customer-invoicing.md`.
//!
//! The domain owns access, rollout and validation; `outbound` implements its
//! ports over MacroDB, PostHog and SQS; `inbound` holds the drafting queue
//! worker. The GraphQL adapter is `graphql_invoicing`.

pub mod domain;

#[cfg(feature = "inbound")]
pub mod inbound;

#[cfg(feature = "outbound")]
pub mod outbound;

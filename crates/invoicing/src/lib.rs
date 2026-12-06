#![deny(missing_docs)]
//! Customer invoicing (the Billing section): team settings, tax rates, the
//! product catalogue, billing profiles on CRM companies, their sites and
//! customer prices. See `docs/design/customer-invoicing.md`.
//!
//! The domain owns access, rollout and validation; `outbound` implements its
//! ports over MacroDB and PostHog. The GraphQL adapter is `graphql_invoicing`.

pub mod domain;

#[cfg(feature = "outbound")]
pub mod outbound;

//! Typed GraphQL inbound adapter for invoicing: the viewer's team settings,
//! member access, tax rates, product catalogue, customers' billing profiles
//! with their sites and own prices, price resolution, recurring services and
//! draft invoices, with the mutations that change them. Policy lives in the `invoicing` domain service; this
//! crate mints receipts, maps types and maps errors.
#![deny(missing_docs)]

mod context;
mod inputs;
mod invoice_inputs;
mod invoice_mutation;
mod invoice_objects;
mod mutation;
mod objects;
mod query;

#[cfg(test)]
mod test;

pub use context::InvoicingGraphqlContext;
pub use inputs::{
    CreateInvoicingCustomerInput, CreateInvoicingProductInput, CreateInvoicingSiteInput,
    CreateInvoicingTaxRateInput, UpdateInvoicingCustomerInput, UpdateInvoicingProductInput,
    UpdateInvoicingSettingsInput, UpdateInvoicingSiteInput, UpdateInvoicingTaxRateInput,
};
pub use invoice_inputs::{
    AddInvoicingInvoiceLineInput, CreateInvoicingOneOffInvoiceInput,
    CreateInvoicingRecurringServiceInput, UpdateInvoicingInvoiceHeaderInput,
    UpdateInvoicingInvoiceLineInput, UpdateInvoicingRecurringServiceInput,
};
pub use invoice_mutation::InvoiceMutations;
pub use invoice_objects::{
    GraphqlInvoicingInvoice, GraphqlInvoicingInvoiceEvent, GraphqlInvoicingInvoiceEventKind,
    GraphqlInvoicingInvoiceLine, GraphqlInvoicingInvoicePage, GraphqlInvoicingInvoiceStatus,
    GraphqlInvoicingLineKind, GraphqlInvoicingRecurringService, GraphqlInvoicingRecurringStatus,
};
pub use mutation::{CatalogueMutations, InvoicingMutationRoot};
pub use objects::{
    GraphqlInvoicing, GraphqlInvoicingAccess, GraphqlInvoicingCustomer,
    GraphqlInvoicingCustomerPage, GraphqlInvoicingCustomerPrice, GraphqlInvoicingCustomerStatus,
    GraphqlInvoicingMemberAccess, GraphqlInvoicingPriceSource, GraphqlInvoicingProduct,
    GraphqlInvoicingProductKind, GraphqlInvoicingProductPage, GraphqlInvoicingResolvedPrice,
    GraphqlInvoicingSettings, GraphqlInvoicingSite, GraphqlInvoicingTaxRate,
};
pub use query::resolve_invoicing;

use async_graphql::{ErrorExtensions, MaybeUndefined};
use invoicing::domain::models::InvoicingError;

/// An error with a machine-readable `code` extension the web reads.
fn coded(message: impl Into<String>, code: &'static str) -> async_graphql::Error {
    async_graphql::Error::new(message.into()).extend_with(|_, extensions| {
        extensions.set("code", code);
    })
}

/// A rejected argument.
pub(crate) fn bad_input(message: impl Into<String>) -> async_graphql::Error {
    coded(message, "BAD_USER_INPUT")
}

/// A domain failure as the client sees it; storage failures say nothing
/// about their cause.
pub(crate) fn graphql_error(error: InvoicingError) -> async_graphql::Error {
    let code = match &error {
        InvoicingError::Unavailable => "UNAVAILABLE",
        InvoicingError::AccessDenied | InvoicingError::AdminRequired => "FORBIDDEN",
        InvoicingError::NotFound(_) => "NOT_FOUND",
        InvoicingError::Invalid(_) => "BAD_USER_INPUT",
        InvoicingError::Conflict(_) => "CONFLICT",
        InvoicingError::Internal(_) => {
            // The cause can quote stored values, so only its kind is logged;
            // the domain span recorded where it failed.
            tracing::error!(error_kind = error.kind(), "invoicing request failed");
            return coded("internal error", "INTERNAL_SERVER_ERROR");
        }
    };
    coded(error.to_string(), code)
}

/// A clearable input field: absent leaves it, `null` clears it.
pub(crate) fn tri<T>(value: MaybeUndefined<T>) -> Option<Option<T>> {
    match value {
        MaybeUndefined::Undefined => None,
        MaybeUndefined::Null => Some(None),
        MaybeUndefined::Value(value) => Some(Some(value)),
    }
}

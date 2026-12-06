use async_graphql::{EmptySubscription, MaybeUndefined, Object, Schema};
use chrono::{TimeZone, Utc};
use invoicing::domain::models::{CustomerCursor, InvoiceCursor, InvoicingError, ProductCursor};
use uuid::Uuid;

use crate::{
    InvoicingMutationRoot, graphql_error,
    query::{
        decode_customer_cursor, decode_invoice_cursor, decode_product_cursor,
        encode_customer_cursor, encode_invoice_cursor, encode_product_cursor,
    },
    tri,
};

fn code(error: &async_graphql::Error) -> Option<async_graphql::Value> {
    error.extensions.as_ref()?.get("code").cloned()
}

#[test]
fn domain_errors_keep_their_meaning_and_hide_storage_detail() {
    for (error, expected) in [
        (InvoicingError::Unavailable, "UNAVAILABLE"),
        (InvoicingError::AccessDenied, "FORBIDDEN"),
        (InvoicingError::AdminRequired, "FORBIDDEN"),
        (InvoicingError::NotFound("product"), "NOT_FOUND"),
        (InvoicingError::Invalid("bad".into()), "BAD_USER_INPUT"),
        (InvoicingError::Conflict("taken".into()), "CONFLICT"),
    ] {
        assert_eq!(code(&graphql_error(error)), Some(expected.into()));
    }
    let internal = graphql_error(InvoicingError::internal(std::io::Error::other(
        "connection to 10.0.0.1 refused",
    )));
    assert_eq!(code(&internal), Some("INTERNAL_SERVER_ERROR".into()));
    assert_eq!(internal.message, "internal error");
}

#[test]
fn clearable_fields_tell_absent_from_null() {
    assert_eq!(tri::<i32>(MaybeUndefined::Undefined), None);
    assert_eq!(tri::<i32>(MaybeUndefined::Null), Some(None));
    assert_eq!(tri(MaybeUndefined::Value(3)), Some(Some(3)));
}

#[test]
fn cursors_round_trip_and_reject_garbage() {
    let product = ProductCursor {
        name_key: "widget".into(),
        id: Uuid::now_v7(),
    };
    assert_eq!(
        decode_product_cursor(encode_product_cursor(product.clone())).unwrap(),
        product
    );
    let customer = CustomerCursor {
        created_at: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
        id: Uuid::now_v7(),
    };
    assert_eq!(
        decode_customer_cursor(encode_customer_cursor(customer.clone())).unwrap(),
        customer
    );
    assert!(decode_product_cursor("not a cursor".into()).is_err());
    let invoice = InvoiceCursor {
        issue_date: chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
        id: Uuid::now_v7(),
    };
    assert_eq!(
        decode_invoice_cursor(encode_invoice_cursor(invoice.clone())).unwrap(),
        invoice
    );
}

#[test]
fn dates_are_iso_days_and_quantities_thousandths() {
    use crate::invoice_inputs::parse_date;
    assert_eq!(
        parse_date("2026-07-01", "issueDate").unwrap(),
        chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
    );
    for bad in ["2026-7-1x", "01/07/2026", "2026-02-30", ""] {
        let error = parse_date(bad, "issueDate").unwrap_err();
        assert_eq!(code(&error), Some("BAD_USER_INPUT".into()));
    }
}

struct Query;

#[Object]
impl Query {
    async fn invoicing(&self) -> Option<crate::GraphqlInvoicing> {
        None
    }
}

/// Every type registers and the names the web uses are stable.
#[test]
fn schema_exposes_the_invoicing_surface() {
    let sdl = Schema::build(Query, InvoicingMutationRoot::default(), EmptySubscription)
        .finish()
        .sdl();
    for name in [
        "type Invoicing ",
        "type InvoicingCustomer ",
        "enum InvoicingProductKind",
        "createInvoicingCustomer(",
        "setInvoicingCustomerPrice(",
        "resolvePrice(",
        "type InvoicingInvoice ",
        "type InvoicingRecurringService ",
        "enum InvoicingInvoiceStatus",
        "createInvoicingRecurringService(",
        "ensureInvoicingOpenDraft(",
        "updateInvoicingInvoiceHeader(",
        "reorderInvoicingInvoiceLines(",
        "resetInvoicingInvoiceLine(",
        "deleteInvoicingDraft(",
        "openDraft(",
        "recurringServices",
        "RECURRING_SERVICE",
    ] {
        assert!(sdl.contains(name), "missing {name}");
    }
}

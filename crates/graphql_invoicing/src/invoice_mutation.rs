//! Recurring service and draft invoice mutations. Each invoice edit names the
//! `rowVersion` it was made against and returns the invoice with its lines;
//! a stale version is refused with `CONFLICT`.

use std::sync::Arc;

use async_graphql::{Context, ID, Object};
use graphql_common::parse_id;
use invoicing::domain::{auth::InvoicingTeamReceipt, models::InvoiceWithLines};

use crate::{
    context::team,
    graphql_error,
    invoice_inputs::{
        AddInvoicingInvoiceLineInput, CreateInvoicingOneOffInvoiceInput,
        CreateInvoicingRecurringServiceInput, UpdateInvoicingInvoiceHeaderInput,
        UpdateInvoicingInvoiceLineInput, UpdateInvoicingRecurringServiceInput,
    },
    invoice_objects::{GraphqlInvoicingInvoice, GraphqlInvoicingRecurringService},
};

/// Recurring service and draft invoice mutations, merged into
/// [`crate::InvoicingMutationRoot`].
#[derive(Default)]
pub struct InvoiceMutations;

fn loaded(team: InvoicingTeamReceipt, invoice: InvoiceWithLines) -> GraphqlInvoicingInvoice {
    GraphqlInvoicingInvoice {
        team: Arc::new(team),
        invoice: invoice.invoice,
        lines: Some(invoice.lines),
    }
}

#[Object]
impl InvoiceMutations {
    /// Add a recurring service; the open draft gains its line when one is due.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn create_invoicing_recurring_service(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoicingRecurringServiceInput,
    ) -> async_graphql::Result<GraphqlInvoicingRecurringService> {
        let service = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let created = services
            .service()
            .create_recurring_service(&team, service)
            .await
            .map_err(graphql_error)?;
        Ok(created.into())
    }

    /// Change, pause or end a recurring service; the open draft follows.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_recurring_service(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateInvoicingRecurringServiceInput,
    ) -> async_graphql::Result<GraphqlInvoicingRecurringService> {
        let id = parse_id(id, "id")?;
        let patch = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let updated = services
            .service()
            .update_recurring_service(&team, id, patch)
            .await
            .map_err(graphql_error)?;
        Ok(updated.into())
    }

    /// Delete a recurring service and its open draft lines; refused once
    /// another invoice bills it (end it instead).
    #[tracing::instrument(skip_all, err(Debug))]
    async fn delete_invoicing_recurring_service(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<ID> {
        let parsed = parse_id(id.clone(), "id")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .delete_recurring_service(&team, parsed)
            .await
            .map_err(graphql_error)?;
        Ok(id)
    }

    /// The customer's (or site's) open monthly draft, made if missing, with
    /// every recurring line due on it.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn ensure_invoicing_open_draft(
        &self,
        ctx: &Context<'_>,
        customer_id: ID,
        site_id: Option<ID>,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let customer_id = parse_id(customer_id, "customerId")?;
        let site_id = site_id.map(|id| parse_id(id, "siteId")).transpose()?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .ensure_open_draft(&team, customer_id, site_id)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Draft a one-off invoice with any dates.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn create_invoicing_one_off_invoice(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoicingOneOffInvoiceInput,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let request = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .create_one_off_invoice(&team, request)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Change a draft's site, issue date or due date. A monthly draft
    /// changes only its due date.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_invoice_header(
        &self,
        ctx: &Context<'_>,
        id: ID,
        row_version: i64,
        input: UpdateInvoicingInvoiceHeaderInput,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let id = parse_id(id, "id")?;
        let patch = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .update_header(&team, id, row_version, patch)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Delete a draft. A monthly draft comes back on the next daily run while
    /// a recurring service is due on it.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn delete_invoicing_draft(
        &self,
        ctx: &Context<'_>,
        id: ID,
        row_version: i64,
    ) -> async_graphql::Result<ID> {
        let parsed = parse_id(id.clone(), "id")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .delete_draft(&team, parsed, row_version)
            .await
            .map_err(graphql_error)?;
        Ok(id)
    }

    /// Add a product, labour or text line.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn add_invoicing_invoice_line(
        &self,
        ctx: &Context<'_>,
        invoice_id: ID,
        row_version: i64,
        input: AddInvoicingInvoiceLineInput,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let invoice_id = parse_id(invoice_id, "invoiceId")?;
        let line = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .add_line(&team, invoice_id, row_version, line)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Change a line; a changed recurring line stops following its service.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_invoice_line(
        &self,
        ctx: &Context<'_>,
        invoice_id: ID,
        line_id: ID,
        row_version: i64,
        input: UpdateInvoicingInvoiceLineInput,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let invoice_id = parse_id(invoice_id, "invoiceId")?;
        let line_id = parse_id(line_id, "lineId")?;
        let patch = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .update_line(&team, invoice_id, line_id, row_version, patch)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Remove a product, labour or text line. A recurring line is changed
    /// through its service instead (`CONFLICT`).
    #[tracing::instrument(skip_all, err(Debug))]
    async fn remove_invoicing_invoice_line(
        &self,
        ctx: &Context<'_>,
        invoice_id: ID,
        line_id: ID,
        row_version: i64,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let invoice_id = parse_id(invoice_id, "invoiceId")?;
        let line_id = parse_id(line_id, "lineId")?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .remove_line(&team, invoice_id, line_id, row_version)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Put the lines in the order of `lineIds`, which names every line once.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn reorder_invoicing_invoice_lines(
        &self,
        ctx: &Context<'_>,
        invoice_id: ID,
        row_version: i64,
        line_ids: Vec<ID>,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let invoice_id = parse_id(invoice_id, "invoiceId")?;
        let line_ids = line_ids
            .into_iter()
            .map(|id| parse_id(id, "lineIds"))
            .collect::<async_graphql::Result<Vec<_>>>()?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .reorder_lines(&team, invoice_id, row_version, line_ids)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }

    /// Make a hand-edited recurring line follow its service again.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn reset_invoicing_invoice_line(
        &self,
        ctx: &Context<'_>,
        invoice_id: ID,
        line_id: ID,
        row_version: i64,
    ) -> async_graphql::Result<GraphqlInvoicingInvoice> {
        let invoice_id = parse_id(invoice_id, "invoiceId")?;
        let line_id = parse_id(line_id, "lineId")?;
        let (services, team) = team(ctx).await?;
        let draft = services
            .service()
            .reset_line(&team, invoice_id, line_id, row_version)
            .await
            .map_err(graphql_error)?;
        Ok(loaded(team, draft))
    }
}

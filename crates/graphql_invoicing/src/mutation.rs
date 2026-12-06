//! Invoicing mutations delegating to the domain service. Each returns the
//! changed record with its id, so a normalized cache updates without
//! refetching; deletes return the deleted id. Step 1's settings, catalogue
//! and customers are here; recurring services and drafts are in
//! [`crate::invoice_mutation`].

use std::sync::Arc;

use async_graphql::{Context, ID, MergedObject, Object};
use graphql_common::parse_id;

use crate::{
    CreateInvoicingCustomerInput, CreateInvoicingProductInput, CreateInvoicingSiteInput,
    CreateInvoicingTaxRateInput, GraphqlInvoicingCustomer, GraphqlInvoicingCustomerPrice,
    GraphqlInvoicingMemberAccess, GraphqlInvoicingProduct, GraphqlInvoicingSettings,
    GraphqlInvoicingSite, GraphqlInvoicingTaxRate, UpdateInvoicingCustomerInput,
    UpdateInvoicingProductInput, UpdateInvoicingSettingsInput, UpdateInvoicingSiteInput,
    UpdateInvoicingTaxRateInput,
    context::{self, team},
    graphql_error,
    invoice_mutation::InvoiceMutations,
};

/// Root invoicing mutations composed into the complete schema.
#[derive(MergedObject, Default)]
pub struct InvoicingMutationRoot(CatalogueMutations, InvoiceMutations);

/// Settings, access, catalogue and customer mutations.
#[derive(Default)]
pub struct CatalogueMutations;

#[Object]
impl CatalogueMutations {
    /// Change the team's invoicing settings. Team admin or owner.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_settings(
        &self,
        ctx: &Context<'_>,
        input: UpdateInvoicingSettingsInput,
    ) -> async_graphql::Result<GraphqlInvoicingSettings> {
        let patch = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let settings = services
            .service()
            .update_settings(&team, patch)
            .await
            .map_err(graphql_error)?;
        Ok(settings.into())
    }

    /// Turn a member's invoicing access on or off. Team admin or owner;
    /// admins and owners always have access.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn set_invoicing_member_access(
        &self,
        ctx: &Context<'_>,
        user_id: String,
        enabled: bool,
    ) -> async_graphql::Result<GraphqlInvoicingMemberAccess> {
        let (services, team) = team(ctx).await?;
        let member = services
            .service()
            .set_member_access(&team, &user_id, enabled)
            .await
            .map_err(graphql_error)?;
        Ok(member.into())
    }

    /// Add a tax rate. Team admin or owner.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn create_invoicing_tax_rate(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoicingTaxRateInput,
    ) -> async_graphql::Result<GraphqlInvoicingTaxRate> {
        let (services, team) = team(ctx).await?;
        let rate = services
            .service()
            .create_tax_rate(&team, input.into_domain())
            .await
            .map_err(graphql_error)?;
        Ok(rate.into())
    }

    /// Change a tax rate. Team admin or owner.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_tax_rate(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateInvoicingTaxRateInput,
    ) -> async_graphql::Result<GraphqlInvoicingTaxRate> {
        let id = parse_id(id, "id")?;
        let (services, team) = team(ctx).await?;
        let rate = services
            .service()
            .update_tax_rate(&team, id, input.into_domain())
            .await
            .map_err(graphql_error)?;
        Ok(rate.into())
    }

    /// Delete a tax rate no product or setting uses. Team admin or owner.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn delete_invoicing_tax_rate(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<ID> {
        let uuid = parse_id(id.clone(), "id")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .delete_tax_rate(&team, uuid)
            .await
            .map_err(graphql_error)?;
        Ok(id)
    }

    /// Add a product to the catalogue.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn create_invoicing_product(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoicingProductInput,
    ) -> async_graphql::Result<GraphqlInvoicingProduct> {
        let product = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let product = services
            .service()
            .create_product(&team, product)
            .await
            .map_err(graphql_error)?;
        Ok(product.into())
    }

    /// Change a product.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_product(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateInvoicingProductInput,
    ) -> async_graphql::Result<GraphqlInvoicingProduct> {
        let id = parse_id(id, "id")?;
        let patch = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let product = services
            .service()
            .update_product(&team, id, patch)
            .await
            .map_err(graphql_error)?;
        Ok(product.into())
    }

    /// Archive or restore a product; repeating either is harmless.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn set_invoicing_product_archived(
        &self,
        ctx: &Context<'_>,
        id: ID,
        archived: bool,
    ) -> async_graphql::Result<GraphqlInvoicingProduct> {
        let id = parse_id(id, "id")?;
        let (services, team) = team(ctx).await?;
        let product = services
            .service()
            .set_product_archived(&team, id, archived)
            .await
            .map_err(graphql_error)?;
        Ok(product.into())
    }

    /// Delete a product and the customer prices for it.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn delete_invoicing_product(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<ID> {
        let uuid = parse_id(id.clone(), "id")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .delete_product(&team, uuid)
            .await
            .map_err(graphql_error)?;
        Ok(id)
    }

    /// Set up billing for a CRM company the viewer can see that has none.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn create_invoicing_customer(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoicingCustomerInput,
    ) -> async_graphql::Result<GraphqlInvoicingCustomer> {
        let (company_id, customer) = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let company = context::company(ctx, services, company_id).await?;
        let customer = services
            .service()
            .create_customer(&team, &company, customer)
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingCustomer {
            team: Arc::new(team),
            customer,
        })
    }

    /// Change a billing profile.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_customer(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateInvoicingCustomerInput,
    ) -> async_graphql::Result<GraphqlInvoicingCustomer> {
        let id = parse_id(id, "id")?;
        let (services, team) = team(ctx).await?;
        let customer = services
            .service()
            .update_customer(&team, id, input.into_domain())
            .await
            .map_err(graphql_error)?;
        Ok(GraphqlInvoicingCustomer {
            team: Arc::new(team),
            customer,
        })
    }

    /// Add a site to a customer.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn create_invoicing_site(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoicingSiteInput,
    ) -> async_graphql::Result<GraphqlInvoicingSite> {
        let (customer_id, site) = input.into_domain()?;
        let (services, team) = team(ctx).await?;
        let site = services
            .service()
            .create_site(&team, customer_id, site)
            .await
            .map_err(graphql_error)?;
        Ok(site.into())
    }

    /// Change a site.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn update_invoicing_site(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateInvoicingSiteInput,
    ) -> async_graphql::Result<GraphqlInvoicingSite> {
        let id = parse_id(id, "id")?;
        let (services, team) = team(ctx).await?;
        let site = services
            .service()
            .update_site(&team, id, input.into_domain())
            .await
            .map_err(graphql_error)?;
        Ok(site.into())
    }

    /// Delete a billing profile with its sites and own prices. Team admin or
    /// owner.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn delete_invoicing_customer(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<ID> {
        let uuid = parse_id(id.clone(), "id")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .delete_customer(&team, uuid)
            .await
            .map_err(graphql_error)?;
        Ok(id)
    }

    /// Delete a site.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn delete_invoicing_site(&self, ctx: &Context<'_>, id: ID) -> async_graphql::Result<ID> {
        let uuid = parse_id(id.clone(), "id")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .delete_site(&team, uuid)
            .await
            .map_err(graphql_error)?;
        Ok(id)
    }

    /// Set a customer's own price for a product, replacing any it had.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn set_invoicing_customer_price(
        &self,
        ctx: &Context<'_>,
        customer_id: ID,
        product_id: ID,
        price_minor: i64,
    ) -> async_graphql::Result<GraphqlInvoicingCustomerPrice> {
        let customer_id = parse_id(customer_id, "customerId")?;
        let product_id = parse_id(product_id, "productId")?;
        let (services, team) = team(ctx).await?;
        let price = services
            .service()
            .set_customer_price(&team, customer_id, product_id, price_minor)
            .await
            .map_err(graphql_error)?;
        Ok(price.into())
    }

    /// Remove a customer's own price for a product; false when it had none.
    #[tracing::instrument(skip_all, err(Debug))]
    async fn remove_invoicing_customer_price(
        &self,
        ctx: &Context<'_>,
        customer_id: ID,
        product_id: ID,
    ) -> async_graphql::Result<bool> {
        let customer_id = parse_id(customer_id, "customerId")?;
        let product_id = parse_id(product_id, "productId")?;
        let (services, team) = team(ctx).await?;
        services
            .service()
            .remove_customer_price(&team, customer_id, product_id)
            .await
            .map_err(graphql_error)
    }
}

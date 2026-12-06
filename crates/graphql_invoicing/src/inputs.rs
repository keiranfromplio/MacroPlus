//! Mutation inputs. In an update, an absent field is left as it is and an
//! explicit `null` clears a clearable one.

use async_graphql::{ID, InputObject, MaybeUndefined};
use graphql_common::parse_id;
use invoicing::domain::models::{
    CustomerPatch, NewCustomer, NewCustomerSite, NewProduct, NewTaxRate, ProductPatch,
    SettingsPatch, SitePatch, TaxRatePatch,
};

use crate::{GraphqlInvoicingCustomerStatus, GraphqlInvoicingProductKind, tri};

/// A clearable id field, parsed.
fn tri_id(
    value: MaybeUndefined<ID>,
    field: &str,
) -> async_graphql::Result<Option<Option<uuid::Uuid>>> {
    tri(value)
        .map(|id| id.map(|id| parse_id(id, field)).transpose())
        .transpose()
}

/// A change to the team's settings. Team admin or owner.
#[derive(InputObject)]
pub struct UpdateInvoicingSettingsInput {
    /// Switch invoicing on or off; on needs a currency and time zone.
    pub enabled: Option<bool>,
    /// ISO 4217 currency code.
    #[graphql(default)]
    pub currency: MaybeUndefined<String>,
    /// IANA time zone name.
    #[graphql(default)]
    pub time_zone: MaybeUndefined<String>,
    /// The default tax rate.
    #[graphql(default)]
    pub default_tax_rate_id: MaybeUndefined<ID>,
    /// Text before invoice numbers.
    pub number_prefix: Option<String>,
    /// The number the next approved invoice takes.
    pub next_number: Option<i64>,
    /// Day of the month invoices are due, 1 to 28.
    pub due_day: Option<u8>,
    /// Name invoice emails are sent as.
    #[graphql(default)]
    pub sender_name: MaybeUndefined<String>,
    /// Address invoice emails are sent from.
    #[graphql(default)]
    pub sender_email: MaybeUndefined<String>,
    /// Address customers reply to.
    #[graphql(default)]
    pub reply_to: MaybeUndefined<String>,
    /// Text above an invoice's lines.
    #[graphql(default)]
    pub template_intro: MaybeUndefined<String>,
    /// Text at the foot of an invoice.
    #[graphql(default)]
    pub template_footer: MaybeUndefined<String>,
    /// How to pay.
    #[graphql(default)]
    pub payment_details: MaybeUndefined<String>,
}

impl UpdateInvoicingSettingsInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<SettingsPatch> {
        Ok(SettingsPatch {
            enabled: self.enabled,
            currency: tri(self.currency),
            time_zone: tri(self.time_zone),
            default_tax_rate_id: tri_id(self.default_tax_rate_id, "defaultTaxRateId")?,
            number_prefix: self.number_prefix,
            next_number: self.next_number,
            due_day: self.due_day,
            sender_name: tri(self.sender_name),
            sender_email: tri(self.sender_email),
            reply_to: tri(self.reply_to),
            template_intro: tri(self.template_intro),
            template_footer: tri(self.template_footer),
            payment_details: tri(self.payment_details),
            ..SettingsPatch::default()
        })
    }
}

/// A tax rate to add. Team admin or owner.
#[derive(InputObject)]
pub struct CreateInvoicingTaxRateInput {
    /// Name, unique in the team.
    pub name: String,
    /// Rate in basis points, 0 to 10000.
    pub rate_basis_points: u16,
}

impl CreateInvoicingTaxRateInput {
    pub(crate) fn into_domain(self) -> NewTaxRate {
        NewTaxRate {
            name: self.name,
            rate_basis_points: self.rate_basis_points,
            xero_tax_type: None,
        }
    }
}

/// A change to a tax rate. Team admin or owner.
#[derive(InputObject)]
pub struct UpdateInvoicingTaxRateInput {
    /// Name.
    pub name: Option<String>,
    /// Rate in basis points.
    pub rate_basis_points: Option<u16>,
}

impl UpdateInvoicingTaxRateInput {
    pub(crate) fn into_domain(self) -> TaxRatePatch {
        TaxRatePatch {
            name: self.name,
            rate_basis_points: self.rate_basis_points,
            xero_tax_type: None,
        }
    }
}

/// A product to add.
#[derive(InputObject)]
pub struct CreateInvoicingProductInput {
    /// Kind.
    pub kind: GraphqlInvoicingProductKind,
    /// Stock code, unique in the team ignoring case.
    pub sku: Option<String>,
    /// Name.
    pub name: String,
    /// Unit, such as "hour".
    pub unit: Option<String>,
    /// Price before tax, in minor units.
    pub default_price_minor: i64,
    /// Cost, in minor units.
    pub cost_minor: Option<i64>,
    /// Tax rate; absent uses the team's default.
    pub tax_rate_id: Option<ID>,
    /// Default recurring interval in months: 1, 3 or 12.
    pub default_interval_months: Option<u8>,
    /// Recurring services bill in advance by default.
    #[graphql(default = true)]
    pub default_bill_in_advance: bool,
    /// Count stock (physical products only).
    #[graphql(default)]
    pub stock_tracked: bool,
    /// Items carry serial numbers (needs stock tracking).
    #[graphql(default)]
    pub serialised: bool,
}

impl CreateInvoicingProductInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<NewProduct> {
        Ok(NewProduct {
            kind: self.kind.into(),
            sku: self.sku,
            name: self.name,
            unit: self.unit,
            default_price_minor: self.default_price_minor,
            cost_minor: self.cost_minor,
            tax_rate_id: self
                .tax_rate_id
                .map(|id| parse_id(id, "taxRateId"))
                .transpose()?,
            default_interval_months: self.default_interval_months,
            default_bill_in_advance: self.default_bill_in_advance,
            stock_tracked: self.stock_tracked,
            serialised: self.serialised,
            xero_account_code: None,
            xero_item_code: None,
        })
    }
}

/// A change to a product. Archiving has its own mutation.
#[derive(InputObject)]
pub struct UpdateInvoicingProductInput {
    /// Kind.
    pub kind: Option<GraphqlInvoicingProductKind>,
    /// Stock code.
    #[graphql(default)]
    pub sku: MaybeUndefined<String>,
    /// Name.
    pub name: Option<String>,
    /// Unit.
    #[graphql(default)]
    pub unit: MaybeUndefined<String>,
    /// Price before tax, in minor units.
    pub default_price_minor: Option<i64>,
    /// Cost, in minor units.
    #[graphql(default)]
    pub cost_minor: MaybeUndefined<i64>,
    /// Tax rate; null uses the team's default.
    #[graphql(default)]
    pub tax_rate_id: MaybeUndefined<ID>,
    /// Default recurring interval in months.
    #[graphql(default)]
    pub default_interval_months: MaybeUndefined<u8>,
    /// Bill in advance by default.
    pub default_bill_in_advance: Option<bool>,
    /// Count stock.
    pub stock_tracked: Option<bool>,
    /// Serial numbers.
    pub serialised: Option<bool>,
}

impl UpdateInvoicingProductInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<ProductPatch> {
        Ok(ProductPatch {
            kind: self.kind.map(Into::into),
            sku: tri(self.sku),
            name: self.name,
            unit: tri(self.unit),
            default_price_minor: self.default_price_minor,
            cost_minor: tri(self.cost_minor),
            tax_rate_id: tri_id(self.tax_rate_id, "taxRateId")?,
            default_interval_months: tri(self.default_interval_months),
            default_bill_in_advance: self.default_bill_in_advance,
            stock_tracked: self.stock_tracked,
            serialised: self.serialised,
            xero_account_code: None,
            xero_item_code: None,
        })
    }
}

/// A billing profile for a CRM company that has none.
#[derive(InputObject)]
pub struct CreateInvoicingCustomerInput {
    /// The CRM company.
    pub company_id: ID,
    /// Invoice recipients.
    #[graphql(default)]
    pub billing_email_to: Vec<String>,
    /// Invoice copies.
    #[graphql(default)]
    pub billing_email_cc: Vec<String>,
    /// Billing address.
    pub billing_address: Option<String>,
    /// Tax number.
    pub tax_number: Option<String>,
    /// Due day overriding the team's, 1 to 28.
    pub due_day: Option<u8>,
    /// One invoice per site.
    #[graphql(default)]
    pub invoice_per_site: bool,
}

impl CreateInvoicingCustomerInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<(uuid::Uuid, NewCustomer)> {
        Ok((
            parse_id(self.company_id, "companyId")?,
            NewCustomer {
                billing_email_to: self.billing_email_to,
                billing_email_cc: self.billing_email_cc,
                billing_address: self.billing_address,
                tax_number: self.tax_number,
                due_day: self.due_day,
                invoice_per_site: self.invoice_per_site,
            },
        ))
    }
}

/// A change to a billing profile.
#[derive(InputObject)]
pub struct UpdateInvoicingCustomerInput {
    /// Invoice recipients.
    pub billing_email_to: Option<Vec<String>>,
    /// Invoice copies.
    pub billing_email_cc: Option<Vec<String>>,
    /// Billing address.
    #[graphql(default)]
    pub billing_address: MaybeUndefined<String>,
    /// Tax number.
    #[graphql(default)]
    pub tax_number: MaybeUndefined<String>,
    /// Due day overriding the team's; null uses the team's.
    #[graphql(default)]
    pub due_day: MaybeUndefined<u8>,
    /// One invoice per site.
    pub invoice_per_site: Option<bool>,
    /// Whether the customer is billed.
    pub status: Option<GraphqlInvoicingCustomerStatus>,
}

impl UpdateInvoicingCustomerInput {
    pub(crate) fn into_domain(self) -> CustomerPatch {
        CustomerPatch {
            billing_email_to: self.billing_email_to,
            billing_email_cc: self.billing_email_cc,
            billing_address: tri(self.billing_address),
            tax_number: tri(self.tax_number),
            due_day: tri(self.due_day),
            invoice_per_site: self.invoice_per_site,
            status: self.status.map(Into::into),
        }
    }
}

/// A site to add to a customer.
#[derive(InputObject)]
pub struct CreateInvoicingSiteInput {
    /// The customer.
    pub customer_id: ID,
    /// Name, unique per customer.
    pub name: String,
    /// Address.
    pub address: Option<String>,
    /// Recipients for this site's invoices; absent or empty uses the
    /// customer's.
    pub billing_email_to: Option<Vec<String>>,
    /// Copies for this site's invoices.
    pub billing_email_cc: Option<Vec<String>>,
}

impl CreateInvoicingSiteInput {
    pub(crate) fn into_domain(self) -> async_graphql::Result<(uuid::Uuid, NewCustomerSite)> {
        Ok((
            parse_id(self.customer_id, "customerId")?,
            NewCustomerSite {
                name: self.name,
                address: self.address,
                billing_email_to: self.billing_email_to,
                billing_email_cc: self.billing_email_cc,
            },
        ))
    }
}

/// A change to a site.
#[derive(InputObject)]
pub struct UpdateInvoicingSiteInput {
    /// Name.
    pub name: Option<String>,
    /// Address.
    #[graphql(default)]
    pub address: MaybeUndefined<String>,
    /// Own recipients; null or empty uses the customer's.
    #[graphql(default)]
    pub billing_email_to: MaybeUndefined<Vec<String>>,
    /// Own copies.
    #[graphql(default)]
    pub billing_email_cc: MaybeUndefined<Vec<String>>,
}

impl UpdateInvoicingSiteInput {
    pub(crate) fn into_domain(self) -> SitePatch {
        SitePatch {
            name: self.name,
            address: tri(self.address),
            billing_email_to: tri(self.billing_email_to),
            billing_email_cc: tri(self.billing_email_cc),
        }
    }
}

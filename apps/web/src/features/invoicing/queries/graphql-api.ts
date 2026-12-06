import {
  catchToResult,
  type ResultError,
  ThrownResultError,
} from '@core/util/result';
import { fetchGraphqlSoupEntities } from '@queries/soup/graphql/fetch-page';
import {
  CreateInvoicingCustomerDocument,
  CreateInvoicingProductDocument,
  CreateInvoicingSiteDocument,
  CreateInvoicingTaxRateDocument,
  DeleteInvoicingSiteDocument,
  DeleteInvoicingTaxRateDocument,
  InvoicingAccessDocument,
  InvoicingCompanyCustomerDocument,
  InvoicingCompanyPricesDocument,
  InvoicingCompanySitesDocument,
  type InvoicingCustomerFieldsFragment,
  type InvoicingCustomerPriceFieldsFragment,
  type InvoicingCustomerStatus,
  InvoicingCustomersDocument,
  type InvoicingProductFieldsFragment,
  type InvoicingProductKind,
  InvoicingProductsDocument,
  InvoicingSettingsDocument,
  type InvoicingSettingsFieldsFragment,
  type InvoicingSiteFieldsFragment,
  type InvoicingTaxRateFieldsFragment,
  InvoicingTaxRatesDocument,
  RemoveInvoicingCustomerPriceDocument,
  SetInvoicingCustomerPriceDocument,
  SetInvoicingProductArchivedDocument,
  UpdateInvoicingCustomerDocument,
  UpdateInvoicingProductDocument,
  UpdateInvoicingSettingsDocument,
  UpdateInvoicingSiteDocument,
  UpdateInvoicingTaxRateDocument,
} from '@service-storage/graphql/generated/graphql';
import type {
  AnyVariables,
  Client,
  DocumentInput,
  OperationResult,
} from '@urql/core';
import { match } from 'ts-pattern';
import type {
  InvoicingApi,
  InvoicingCall,
  InvoicingErrorCode,
  InvoicingPage,
} from '../context/invoicing-api';
import type {
  BillingInterval,
  Customer,
  CustomerPrice,
  CustomerSite,
  CustomerSiteInput,
  CustomerStatus,
  InvoicingSettings,
  Product,
  ProductInput,
  ProductKind,
  TaxRate,
} from '../core/types';

/**
 * `InvoicingApi` over the invoicing GraphQL API. This is where the feature's
 * vocabulary meets the schema's: the UI keys customers by CRM company and
 * shows its name, while the service keys a billing profile by its own id and
 * knows only the company id, so names are read from the CRM companies, and
 * writes to a company's sites and prices first find its profile.
 *
 * Reads go to the network: the feature's TanStack queries hold the lists and
 * patch them from each write's reply.
 */

const PAGE_SIZE = 100;

/** The service's error codes in the feature's terms. */
function errorCode(code: unknown): InvoicingErrorCode {
  return match(code)
    .with('FORBIDDEN', () => 'FORBIDDEN' as const)
    .with('NOT_FOUND', () => 'NOT_FOUND' as const)
    .with('CONFLICT', () => 'CONFLICT' as const)
    .with('BAD_USER_INPUT', () => 'INVALID' as const)
    .otherwise(() => 'UNAVAILABLE' as const);
}

export function refusal(
  code: InvoicingErrorCode,
  message: string
): ThrownResultError {
  return new ThrownResultError<InvoicingErrorCode>([{ code, message }]);
}

function operationData<Data, Variables extends AnyVariables>(
  result: OperationResult<Data, Variables>
): Data {
  if (result.error) {
    if (result.error.graphQLErrors.length) {
      throw new ThrownResultError(
        result.error.graphQLErrors.map((error) => ({
          code: errorCode(error.extensions.code),
          message: error.message,
        }))
      );
    }
    throw result.error;
  }
  if (!result.data) throw new Error('Invoicing request returned no data');
  return result.data;
}

/** Run a call and keep only the feature's error codes. */
export async function call<T>(run: () => Promise<T>): InvoicingCall<T> {
  const result = await catchToResult(run);
  return result.mapErr((errors) =>
    errors.map(
      (error): ResultError<InvoicingErrorCode> => ({
        ...error,
        code: errorCode(error.code),
      })
    )
  );
}

/** The team's invoicing; the viewer is in no team when it is null. */
export function teamInvoicing<T>(invoicing: T | null | undefined): T {
  if (!invoicing) throw refusal('FORBIDDEN', 'not in a team');
  return invoicing;
}

export const blankToNull = (value: string) =>
  value.trim() === '' ? null : value;
const blankToUndefined = (value: string | undefined) =>
  value === undefined || value.trim() === '' ? undefined : value.trim();
const emptyToNull = (values: string[]) => (values.length ? values : null);

function toSettings(
  fields: InvoicingSettingsFieldsFragment
): InvoicingSettings {
  return {
    enabled: fields.enabled,
    currency: fields.currency ?? null,
    timeZone: fields.timeZone ?? null,
    defaultTaxRateId: fields.defaultTaxRateId ?? null,
    numberPrefix: fields.numberPrefix,
    dueDayOfMonth: fields.dueDay,
    senderName: fields.senderName ?? '',
    senderEmail: fields.senderEmail ?? '',
    replyToEmail: fields.replyTo ?? '',
    introText: fields.templateIntro ?? '',
    footerText: fields.templateFooter ?? '',
    paymentDetails: fields.paymentDetails ?? '',
  };
}

function toTaxRate(fields: InvoicingTaxRateFieldsFragment): TaxRate {
  return { id: fields.id, name: fields.name, rateBps: fields.rateBasisPoints };
}

const PRODUCT_KIND: Record<ProductKind, InvoicingProductKind> = {
  service: 'SERVICE',
  physical: 'PHYSICAL',
  labour: 'LABOUR',
};

const INTERVAL_MONTHS: Record<BillingInterval, number | null> = {
  none: null,
  monthly: 1,
  quarterly: 3,
  annual: 12,
};

function toInterval(months: number | null | undefined): BillingInterval {
  return match(months ?? null)
    .with(1, () => 'monthly' as const)
    .with(3, () => 'quarterly' as const)
    .with(12, () => 'annual' as const)
    .otherwise(() => 'none' as const);
}

export function toProduct(fields: InvoicingProductFieldsFragment): Product {
  return {
    id: fields.id,
    kind: match(fields.kind)
      .with('SERVICE', () => 'service' as const)
      .with('PHYSICAL', () => 'physical' as const)
      .with('LABOUR', () => 'labour' as const)
      .exhaustive(() => 'service' as const),
    sku: fields.sku ?? '',
    name: fields.name,
    unit: fields.unit ?? '',
    defaultPriceMinor: fields.defaultPriceMinor,
    costMinor: fields.costMinor ?? null,
    taxRateId: fields.taxRateId ?? null,
    defaultInterval: toInterval(fields.defaultIntervalMonths),
    billInAdvance: fields.defaultBillInAdvance,
    stockTracked: fields.stockTracked,
    serialised: fields.serialised,
    archived: fields.archivedAt != null,
  };
}

/** Every field of a product write; on an update, null clears a field. */
function productInput(input: ProductInput) {
  return {
    kind: PRODUCT_KIND[input.kind],
    sku: blankToNull(input.sku),
    name: input.name,
    unit: blankToNull(input.unit),
    defaultPriceMinor: input.defaultPriceMinor,
    costMinor: input.costMinor,
    taxRateId: input.taxRateId,
    defaultIntervalMonths: INTERVAL_MONTHS[input.defaultInterval],
    defaultBillInAdvance: input.billInAdvance,
    stockTracked: input.stockTracked,
    serialised: input.serialised,
  };
}

const CUSTOMER_STATUS: Record<CustomerStatus, InvoicingCustomerStatus> = {
  active: 'ACTIVE',
  inactive: 'INACTIVE',
};

function toCustomer(
  fields: InvoicingCustomerFieldsFragment,
  companyName: string
): Customer {
  return {
    companyId: fields.companyId,
    companyName,
    billingEmailsTo: fields.billingEmailTo,
    billingEmailsCc: fields.billingEmailCc,
    address: fields.billingAddress ?? '',
    taxNumber: fields.taxNumber ?? '',
    dueDayOverride: fields.dueDay ?? null,
    invoicePerSite: fields.invoicePerSite,
    status: match(fields.status)
      .with('ACTIVE', () => 'active' as const)
      .with('INACTIVE', () => 'inactive' as const)
      .exhaustive(() => 'inactive' as const),
  };
}

function toSite(
  fields: InvoicingSiteFieldsFragment,
  companyId: string
): CustomerSite {
  return {
    id: fields.id,
    companyId,
    name: fields.name,
    address: fields.address ?? '',
    billingEmailsTo: fields.billingEmailTo ?? [],
    billingEmailsCc: fields.billingEmailCc ?? [],
  };
}

/** A site write; empty recipients mean the customer's. */
function siteInput(input: CustomerSiteInput) {
  return {
    name: input.name,
    address: blankToNull(input.address),
    billingEmailTo: emptyToNull(input.billingEmailsTo),
    billingEmailCc: emptyToNull(input.billingEmailsCc),
  };
}

function toPrice(
  fields: InvoicingCustomerPriceFieldsFragment,
  companyId: string
): CustomerPrice {
  return {
    companyId,
    productId: fields.productId,
    priceMinor: fields.priceMinor,
  };
}

/** The CRM names of `companyIds`; a company the viewer can't see has none. */
export async function companyNames(
  companyIds: string[],
  signal?: AbortSignal
): Promise<Map<string, string>> {
  if (companyIds.length === 0) return new Map();
  const page = await fetchGraphqlSoupEntities(
    companyIds.map((entityId) => ({ entityType: 'COMPANY', entityId })),
    { signal }
  );
  return new Map(
    page.items.flatMap((item): [string, string][] =>
      item.__typename === 'GraphqlSoupCrmCompany'
        ? [[item.id, item.crmCompanyName ?? '']]
        : []
    )
  );
}

/** Network-only reads and writes over the app's GraphQL client. */
export function graphqlRequests(client: () => Client) {
  async function query<Data, Variables extends AnyVariables>(
    document: DocumentInput<Data, Variables>,
    variables: Variables,
    signal?: AbortSignal
  ) {
    signal?.throwIfAborted();
    const result = await client()
      .query(document, variables, {
        requestPolicy: 'network-only',
        ...(signal ? { fetchOptions: { signal } } : {}),
      })
      .toPromise();
    signal?.throwIfAborted();
    return operationData(result);
  }

  async function mutation<Data, Variables extends AnyVariables>(
    document: DocumentInput<Data, Variables>,
    variables: Variables
  ) {
    return operationData(
      await client().mutation(document, variables).toPromise()
    );
  }

  return { query, mutation };
}

export function createGraphqlInvoicingApi(client: () => Client): InvoicingApi {
  const { query, mutation } = graphqlRequests(client);

  /** A company's billing profile, or null when it has none. */
  async function companyCustomer(companyId: string, signal?: AbortSignal) {
    const data = await query(
      InvoicingCompanyCustomerDocument,
      { companyId },
      signal
    );
    return teamInvoicing(data.user.invoicing).companyCustomer ?? null;
  }

  /** The id of a company's billing profile, for writes that name it. */
  async function customerIdOf(companyId: string) {
    const customer = await companyCustomer(companyId);
    if (!customer) throw refusal('NOT_FOUND', 'customer not found');
    return customer.id;
  }

  async function namedCustomer(
    fields: InvoicingCustomerFieldsFragment,
    signal?: AbortSignal
  ) {
    const names = await companyNames([fields.companyId], signal);
    return toCustomer(fields, names.get(fields.companyId) ?? '');
  }

  return {
    getAccess: (options) =>
      call(async () => {
        const data = await query(InvoicingAccessDocument, {}, options?.signal);
        const access = data.user.invoicing?.access;
        return {
          allowed: access?.hasAccess ?? false,
          isAdmin: access?.isAdmin ?? false,
        };
      }),

    getSettings: (options) =>
      call(async () => {
        const data = await query(
          InvoicingSettingsDocument,
          {},
          options?.signal
        );
        return toSettings(teamInvoicing(data.user.invoicing).settings);
      }),
    // `enabled` is not part of the form, so a save leaves it as it is.
    saveSettings: (input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingSettingsDocument, {
          input: {
            currency: input.currency,
            timeZone: input.timeZone,
            defaultTaxRateId: input.defaultTaxRateId,
            numberPrefix: input.numberPrefix,
            dueDay: input.dueDayOfMonth,
            senderName: blankToNull(input.senderName),
            senderEmail: blankToNull(input.senderEmail),
            replyTo: blankToNull(input.replyToEmail),
            templateIntro: blankToNull(input.introText),
            templateFooter: blankToNull(input.footerText),
            paymentDetails: blankToNull(input.paymentDetails),
          },
        });
        return toSettings(data.updateInvoicingSettings);
      }),

    // Only `enabled` is sent: the service leaves every field a change omits.
    // It refuses turning on without a currency and a time zone (`INVALID`).
    setInvoicingEnabled: (enabled) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingSettingsDocument, {
          input: { enabled },
        });
        return toSettings(data.updateInvoicingSettings);
      }),

    listTaxRates: (options) =>
      call(async () => {
        const data = await query(
          InvoicingTaxRatesDocument,
          {},
          options?.signal
        );
        return teamInvoicing(data.user.invoicing).taxRates.map(toTaxRate);
      }),
    createTaxRate: (input) =>
      call(async () => {
        const data = await mutation(CreateInvoicingTaxRateDocument, {
          input: { name: input.name, rateBasisPoints: input.rateBps },
        });
        return toTaxRate(data.createInvoicingTaxRate);
      }),
    updateTaxRate: (id, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingTaxRateDocument, {
          id,
          input: { name: input.name, rateBasisPoints: input.rateBps },
        });
        return toTaxRate(data.updateInvoicingTaxRate);
      }),
    deleteTaxRate: (id) =>
      call(async () => {
        await mutation(DeleteInvoicingTaxRateDocument, { id });
      }),

    listProducts: (options) =>
      call(async (): Promise<InvoicingPage<Product>> => {
        const data = await query(
          InvoicingProductsDocument,
          {
            search: blankToUndefined(options?.search),
            after: options?.after,
            limit: PAGE_SIZE,
          },
          options?.signal
        );
        const page = teamInvoicing(data.user.invoicing).products;
        return {
          items: page.items.map(toProduct),
          nextCursor: page.nextCursor ?? null,
        };
      }),
    createProduct: (input) =>
      call(async () => {
        const data = await mutation(CreateInvoicingProductDocument, {
          input: productInput(input),
        });
        return toProduct(data.createInvoicingProduct);
      }),
    updateProduct: (id, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingProductDocument, {
          id,
          input: productInput(input),
        });
        return toProduct(data.updateInvoicingProduct);
      }),
    setProductArchived: (id, archived) =>
      call(async () => {
        const data = await mutation(SetInvoicingProductArchivedDocument, {
          id,
          archived,
        });
        return toProduct(data.setInvoicingProductArchived);
      }),

    listCustomers: (options) =>
      call(async (): Promise<InvoicingPage<Customer>> => {
        const data = await query(
          InvoicingCustomersDocument,
          {
            search: blankToUndefined(options?.search),
            after: options?.after,
            limit: PAGE_SIZE,
          },
          options?.signal
        );
        const page = teamInvoicing(data.user.invoicing).customers;
        const names = await companyNames(
          page.items.map((customer) => customer.companyId),
          options?.signal
        );
        return {
          items: page.items.map((customer) =>
            toCustomer(customer, names.get(customer.companyId) ?? '')
          ),
          nextCursor: page.nextCursor ?? null,
        };
      }),
    getCustomer: (companyId, options) =>
      call(async () => {
        const customer = await companyCustomer(companyId, options?.signal);
        return customer ? await namedCustomer(customer, options?.signal) : null;
      }),
    // A new profile is active; status changes go through `updateCustomer`.
    createCustomer: (companyId, input) =>
      call(async () => {
        const data = await mutation(CreateInvoicingCustomerDocument, {
          input: {
            companyId,
            billingEmailTo: input.billingEmailsTo,
            billingEmailCc: input.billingEmailsCc,
            billingAddress: blankToNull(input.address),
            taxNumber: blankToNull(input.taxNumber),
            dueDay: input.dueDayOverride,
            invoicePerSite: input.invoicePerSite,
          },
        });
        return await namedCustomer(data.createInvoicingCustomer);
      }),
    updateCustomer: (companyId, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingCustomerDocument, {
          id: await customerIdOf(companyId),
          input: {
            billingEmailTo: input.billingEmailsTo,
            billingEmailCc: input.billingEmailsCc,
            billingAddress: blankToNull(input.address),
            taxNumber: blankToNull(input.taxNumber),
            dueDay: input.dueDayOverride,
            invoicePerSite: input.invoicePerSite,
            status: CUSTOMER_STATUS[input.status],
          },
        });
        return await namedCustomer(data.updateInvoicingCustomer);
      }),

    listSites: (companyId, options) =>
      call(async () => {
        const data = await query(
          InvoicingCompanySitesDocument,
          { companyId },
          options?.signal
        );
        const customer = teamInvoicing(data.user.invoicing).companyCustomer;
        return (customer?.sites ?? []).map((site) => toSite(site, companyId));
      }),
    createSite: (companyId, input) =>
      call(async () => {
        const data = await mutation(CreateInvoicingSiteDocument, {
          input: {
            customerId: await customerIdOf(companyId),
            ...siteInput(input),
          },
        });
        return toSite(data.createInvoicingSite, companyId);
      }),
    updateSite: (companyId, siteId, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingSiteDocument, {
          id: siteId,
          input: siteInput(input),
        });
        return toSite(data.updateInvoicingSite, companyId);
      }),
    deleteSite: (_companyId, siteId) =>
      call(async () => {
        await mutation(DeleteInvoicingSiteDocument, { id: siteId });
      }),

    listCustomerPrices: (companyId, options) =>
      call(async () => {
        const data = await query(
          InvoicingCompanyPricesDocument,
          { companyId },
          options?.signal
        );
        const customer = teamInvoicing(data.user.invoicing).companyCustomer;
        return (customer?.prices ?? []).map((price) =>
          toPrice(price, companyId)
        );
      }),
    setCustomerPrice: (companyId, productId, priceMinor) =>
      call(async () => {
        const data = await mutation(SetInvoicingCustomerPriceDocument, {
          customerId: await customerIdOf(companyId),
          productId,
          priceMinor,
        });
        return toPrice(data.setInvoicingCustomerPrice, companyId);
      }),
    clearCustomerPrice: (companyId, productId) =>
      call(async () => {
        await mutation(RemoveInvoicingCustomerPriceDocument, {
          customerId: await customerIdOf(companyId),
          productId,
        });
      }),
  };
}

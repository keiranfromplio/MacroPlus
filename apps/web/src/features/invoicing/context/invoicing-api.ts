import type { ResultError } from '@core/util/result';
import type { Result } from 'neverthrow';
import type {
  Customer,
  CustomerInput,
  CustomerPrice,
  CustomerSite,
  CustomerSiteInput,
  InvoicingSettings,
  Product,
  ProductInput,
  SettingsInput,
  TaxRate,
  TaxRateInput,
} from '../core/types';

/**
 * What the Billing section asks of the invoicing service, in the feature's own
 * vocabulary. The production adapter (`invoicing-adapter.ts`) implements this
 * over GraphQL; the feature's queries, primitives and views depend only on
 * this shape, so a schema rename is confined to the adapter.
 *
 * Every call is team-scoped by the caller's session. Amounts are integer minor
 * units. The service is the authority on access and on admin-only writes; the
 * UI mirrors it, it does not enforce it.
 */

export type InvoicingErrorCode =
  | 'FORBIDDEN'
  | 'NOT_FOUND'
  | 'CONFLICT'
  | 'INVALID'
  | 'UNAVAILABLE';

export type InvoicingCall<T> = Promise<
  Result<T, ResultError<InvoicingErrorCode>[]>
>;

export type InvoicingReadOptions = { signal?: AbortSignal };

/** A list read one keyset page at a time. */
export type InvoicingPageOptions = InvoicingReadOptions & {
  /** The `nextCursor` of the page before; absent for the first page. */
  after?: string;
};

/** What a product page can be narrowed to. */
export type InvoicingProductsOptions = InvoicingPageOptions & {
  /** Matches the name or SKU, ignoring case; absent or blank lists everything. */
  search?: string;
};

/** What a customer page can be narrowed to. */
export type InvoicingCustomersOptions = InvoicingPageOptions & {
  /**
   * Matches the CRM company's name or domain, ignoring case, on the server;
   * absent or blank lists everything.
   */
  search?: string;
};

/** One page of a list; `nextCursor` is null on the last. */
export type InvoicingPage<T> = { items: T[]; nextCursor: string | null };

/** What the signed-in member may do in the team's Billing section. */
export type InvoicingAccess = {
  /** Billing access: team admins always, other members by the per-member switch. */
  allowed: boolean;
  /** Team admins write settings and, later, approve, send and void. */
  isAdmin: boolean;
};

export type InvoicingApi = {
  getAccess(options?: InvoicingReadOptions): InvoicingCall<InvoicingAccess>;

  getSettings(options?: InvoicingReadOptions): InvoicingCall<InvoicingSettings>;
  /** Admin only. Leaves `enabled` as it is. */
  saveSettings(input: SettingsInput): InvoicingCall<InvoicingSettings>;
  /**
   * Admin only. Turns Billing on or off for the team. `INVALID` when turning
   * on before a currency and a time zone are saved.
   */
  setInvoicingEnabled(enabled: boolean): InvoicingCall<InvoicingSettings>;

  listTaxRates(options?: InvoicingReadOptions): InvoicingCall<TaxRate[]>;
  /** Admin only. */
  createTaxRate(input: TaxRateInput): InvoicingCall<TaxRate>;
  /** Admin only. */
  updateTaxRate(id: string, input: TaxRateInput): InvoicingCall<TaxRate>;
  /** Admin only. `CONFLICT` while a product or the settings use the rate. */
  deleteTaxRate(id: string): InvoicingCall<void>;

  /**
   * A page of products by name, archived ones included. A search narrows the
   * whole catalogue on the server; keyset paging continues under the same
   * search term.
   */
  listProducts(
    options?: InvoicingProductsOptions
  ): InvoicingCall<InvoicingPage<Product>>;
  /** `CONFLICT` when the SKU is taken. */
  createProduct(input: ProductInput): InvoicingCall<Product>;
  updateProduct(id: string, input: ProductInput): InvoicingCall<Product>;
  setProductArchived(id: string, archived: boolean): InvoicingCall<Product>;

  /**
   * A page of companies with a billing profile, newest first, with their CRM
   * names. A search narrows every customer on the server.
   */
  listCustomers(
    options?: InvoicingCustomersOptions
  ): InvoicingCall<InvoicingPage<Customer>>;
  /** Null when the company has no billing profile. */
  getCustomer(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<Customer | null>;
  /** Sets up billing for a CRM company. `CONFLICT` when it already has a profile. */
  createCustomer(
    companyId: string,
    input: CustomerInput
  ): InvoicingCall<Customer>;
  updateCustomer(
    companyId: string,
    input: CustomerInput
  ): InvoicingCall<Customer>;

  listSites(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<CustomerSite[]>;
  createSite(
    companyId: string,
    input: CustomerSiteInput
  ): InvoicingCall<CustomerSite>;
  updateSite(
    companyId: string,
    siteId: string,
    input: CustomerSiteInput
  ): InvoicingCall<CustomerSite>;
  deleteSite(companyId: string, siteId: string): InvoicingCall<void>;

  listCustomerPrices(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<CustomerPrice[]>;
  setCustomerPrice(
    companyId: string,
    productId: string,
    priceMinor: number
  ): InvoicingCall<CustomerPrice>;
  clearCustomerPrice(companyId: string, productId: string): InvoicingCall<void>;
};

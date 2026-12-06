import type { ResultError } from '@core/util/result';
import { err, ok } from 'neverthrow';
import type {
  InvoicingAccess,
  InvoicingApi,
  InvoicingCall,
  InvoicingErrorCode,
  InvoicingPage,
  InvoicingPageOptions,
} from '../context/invoicing-api';
import type {
  Customer,
  CustomerPrice,
  CustomerSite,
  InvoicingSettings,
  Product,
  TaxRate,
} from '../core/types';

/**
 * TEST AND BROWSER-FIXTURE ONLY. An `InvoicingApi` that keeps everything in
 * memory so unit tests and a browser fixture can drive the feature without a
 * service. It is never a production fallback: the app builds its api in
 * `invoicing-adapter.ts`, and a missing provider throws.
 *
 * It mirrors the service's visible rules: admin-only settings writes, a
 * unique SKU, a tax rate that is in use cannot be deleted, one profile per
 * company. Names here are invented.
 */

export type InMemorySeed = {
  /** Items per list page, as the service's keyset pages; 50 by default. */
  pageSize?: number;
  access?: InvoicingAccess;
  settings?: Partial<InvoicingSettings>;
  taxRates?: TaxRate[];
  products?: Product[];
  customers?: Customer[];
  sites?: CustomerSite[];
  prices?: CustomerPrice[];
};

const DEFAULT_SETTINGS: InvoicingSettings = {
  currency: 'USD',
  timeZone: 'UTC',
  defaultTaxRateId: null,
  numberPrefix: 'INV-',
  dueDayOfMonth: 14,
  senderName: '',
  senderEmail: '',
  replyToEmail: '',
  introText: '',
  footerText: '',
  paymentDetails: '',
};

/** A page of `items` after the cursor `options.after`, the index it starts at. */
function pageOf<T>(
  items: T[],
  options: InvoicingPageOptions | undefined,
  size: number
): InvoicingPage<T> {
  const start = Number(options?.after ?? 0);
  const end = start + size;
  return {
    items: items.slice(start, end),
    nextCursor: end < items.length ? String(end) : null,
  };
}

function failure(code: InvoicingErrorCode): ResultError<InvoicingErrorCode>[] {
  return [{ code, message: code }];
}

export function createInMemoryInvoicingApi(seed: InMemorySeed = {}) {
  let access = seed.access ?? { allowed: true, isAdmin: true };
  let settings: InvoicingSettings = { ...DEFAULT_SETTINGS, ...seed.settings };
  let taxRates = [...(seed.taxRates ?? [])];
  let products = [...(seed.products ?? [])];
  let customers = [...(seed.customers ?? [])];
  let sites = [...(seed.sites ?? [])];
  let prices = [...(seed.prices ?? [])];
  const pageSize = seed.pageSize ?? 50;
  let nextId = 1;
  const newId = (prefix: string) => `${prefix}-${nextId++}`;

  const done = <T>(value: T): InvoicingCall<T> => Promise.resolve(ok(value));
  const fail = <T>(code: InvoicingErrorCode): InvoicingCall<T> =>
    Promise.resolve(err(failure(code)));
  const adminOnly = <T>(run: () => InvoicingCall<T>): InvoicingCall<T> =>
    access.isAdmin ? run() : fail('FORBIDDEN');
  const guarded = <T>(run: () => InvoicingCall<T>): InvoicingCall<T> =>
    access.allowed ? run() : fail('FORBIDDEN');

  const api: InvoicingApi = {
    getAccess: () => done(access),

    getSettings: () => guarded(() => done(settings)),
    saveSettings: (input) =>
      adminOnly(() => {
        settings = { ...input };
        return done(settings);
      }),

    listTaxRates: () => guarded(() => done([...taxRates])),
    createTaxRate: (input) =>
      adminOnly(() => {
        const rate = { id: newId('tax'), ...input };
        taxRates = [...taxRates, rate];
        return done(rate);
      }),
    updateTaxRate: (id, input) =>
      adminOnly(() => {
        if (!taxRates.some((rate) => rate.id === id)) return fail('NOT_FOUND');
        const rate = { id, ...input };
        taxRates = taxRates.map((current) =>
          current.id === id ? rate : current
        );
        return done(rate);
      }),
    deleteTaxRate: (id) =>
      adminOnly(() => {
        const inUse =
          settings.defaultTaxRateId === id ||
          products.some((product) => product.taxRateId === id);
        if (inUse) return fail('CONFLICT');
        taxRates = taxRates.filter((rate) => rate.id !== id);
        return done(undefined);
      }),

    listProducts: (options) =>
      guarded(() => done(pageOf(products, options, pageSize))),
    createProduct: (input) =>
      guarded(() => {
        if (input.sku !== '' && products.some((p) => p.sku === input.sku)) {
          return fail('CONFLICT');
        }
        const product: Product = {
          id: newId('prod'),
          archived: false,
          ...input,
        };
        products = [...products, product];
        return done(product);
      }),
    updateProduct: (id, input) =>
      guarded(() => {
        const existing = products.find((product) => product.id === id);
        if (!existing) return fail('NOT_FOUND');
        const taken =
          input.sku !== '' &&
          products.some((p) => p.id !== id && p.sku === input.sku);
        if (taken) return fail('CONFLICT');
        const product: Product = { ...existing, ...input };
        products = products.map((p) => (p.id === id ? product : p));
        return done(product);
      }),
    setProductArchived: (id, archived) =>
      guarded(() => {
        const existing = products.find((product) => product.id === id);
        if (!existing) return fail('NOT_FOUND');
        const product = { ...existing, archived };
        products = products.map((p) => (p.id === id ? product : p));
        return done(product);
      }),

    listCustomers: (options) =>
      guarded(() => done(pageOf(customers, options, pageSize))),
    getCustomer: (companyId) =>
      guarded(() =>
        done(customers.find((c) => c.companyId === companyId) ?? null)
      ),
    createCustomer: (companyId, input) =>
      guarded(() => {
        if (customers.some((c) => c.companyId === companyId)) {
          return fail('CONFLICT');
        }
        const customer: Customer = {
          companyId,
          companyName: `Company ${companyId}`,
          ...input,
        };
        customers = [...customers, customer];
        return done(customer);
      }),
    updateCustomer: (companyId, input) =>
      guarded(() => {
        const existing = customers.find((c) => c.companyId === companyId);
        if (!existing) return fail('NOT_FOUND');
        const customer = { ...existing, ...input };
        customers = customers.map((c) =>
          c.companyId === companyId ? customer : c
        );
        return done(customer);
      }),

    listSites: (companyId) =>
      guarded(() => done(sites.filter((s) => s.companyId === companyId))),
    createSite: (companyId, input) =>
      guarded(() => {
        const site: CustomerSite = { id: newId('site'), companyId, ...input };
        sites = [...sites, site];
        return done(site);
      }),
    updateSite: (companyId, siteId, input) =>
      guarded(() => {
        const existing = sites.find(
          (s) => s.id === siteId && s.companyId === companyId
        );
        if (!existing) return fail('NOT_FOUND');
        const site = { ...existing, ...input };
        sites = sites.map((s) => (s.id === siteId ? site : s));
        return done(site);
      }),
    deleteSite: (companyId, siteId) =>
      guarded(() => {
        sites = sites.filter(
          (s) => !(s.id === siteId && s.companyId === companyId)
        );
        return done(undefined);
      }),

    listCustomerPrices: (companyId) =>
      guarded(() => done(prices.filter((p) => p.companyId === companyId))),
    setCustomerPrice: (companyId, productId, priceMinor) =>
      guarded(() => {
        const price = { companyId, productId, priceMinor };
        prices = [
          ...prices.filter(
            (p) => !(p.companyId === companyId && p.productId === productId)
          ),
          price,
        ];
        return done(price);
      }),
    clearCustomerPrice: (companyId, productId) =>
      guarded(() => {
        prices = prices.filter(
          (p) => !(p.companyId === companyId && p.productId === productId)
        );
        return done(undefined);
      }),
  };

  return {
    api,
    setAccess(next: InvoicingAccess) {
      access = next;
    },
  };
}

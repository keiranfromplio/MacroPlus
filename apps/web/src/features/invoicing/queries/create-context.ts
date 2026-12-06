import type { Accessor } from 'solid-js';
import type { InvoicesApi } from '../context/invoices-api';
import type { InvoicingApi } from '../context/invoicing-api';
import type { InvoicingContext } from '../context/invoicing-context';
import type { CompanyPickerSource } from '../context/sources';
import {
  createCustomerPricesSource,
  createCustomerSource,
  createCustomersSource,
  createSitesSource,
} from './customers';
import { createInvoiceSource, createInvoicesSource } from './invoices';
import { createProductsSource } from './products';
import { createRecurringServicesSource } from './recurring';
import {
  createAccessSource,
  createSettingsSource,
  createTaxRatesSource,
} from './settings';

const NO_SEARCH = () => '';

/**
 * Builds the feature's capability contract over one `InvoicingApi` and
 * `InvoicesApi`. The
 * production adapter and the browser fixture differ only in the api, the
 * team and how CRM companies are found.
 */
export function createInvoicingContextFromApi(deps: {
  api: InvoicingApi & InvoicesApi;
  teamId: Accessor<string | undefined>;
  createCompanyPicker(search: Accessor<string>): CompanyPickerSource;
}): InvoicingContext {
  const { api, teamId } = deps;
  return {
    teamId,
    createAccess: () => createAccessSource(api, teamId),
    createSettings: () => createSettingsSource(api, teamId),
    createTaxRates: () => createTaxRatesSource(api, teamId),
    createProducts: (search = NO_SEARCH) =>
      createProductsSource(api, teamId, search),
    createCustomers: (search = NO_SEARCH) =>
      createCustomersSource(api, teamId, search),
    createCustomer: (companyId) => createCustomerSource(api, teamId, companyId),
    createSites: (companyId) => createSitesSource(api, teamId, companyId),
    createCustomerPrices: (companyId) =>
      createCustomerPricesSource(api, teamId, companyId),
    createRecurringServices: (companyId) =>
      createRecurringServicesSource(api, teamId, companyId),
    createInvoices: (filter) => createInvoicesSource(api, teamId, filter),
    createInvoice: (invoiceId) => createInvoiceSource(api, teamId, invoiceId),
    createCompanyPicker: deps.createCompanyPicker,
  };
}

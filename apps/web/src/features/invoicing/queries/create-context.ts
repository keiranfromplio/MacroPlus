import type { Accessor } from 'solid-js';
import type { InvoicingApi } from '../context/invoicing-api';
import type { InvoicingContext } from '../context/invoicing-context';
import type { CompanyPickerSource } from '../context/sources';
import {
  createCustomerPricesSource,
  createCustomerSource,
  createCustomersSource,
  createSitesSource,
} from './customers';
import { createProductsSource } from './products';
import {
  createAccessSource,
  createSettingsSource,
  createTaxRatesSource,
} from './settings';

/**
 * Builds the feature's capability contract over one `InvoicingApi`. The
 * production adapter and the browser fixture differ only in the api, the
 * team and how CRM companies are found.
 */
export function createInvoicingContextFromApi(deps: {
  api: InvoicingApi;
  teamId: Accessor<string | undefined>;
  createCompanyPicker(search: Accessor<string>): CompanyPickerSource;
}): InvoicingContext {
  const { api, teamId } = deps;
  return {
    teamId,
    createAccess: () => createAccessSource(api, teamId),
    createSettings: () => createSettingsSource(api, teamId),
    createTaxRates: () => createTaxRatesSource(api, teamId),
    createProducts: () => createProductsSource(api, teamId),
    createCustomers: () => createCustomersSource(api, teamId),
    createCustomer: (companyId) => createCustomerSource(api, teamId, companyId),
    createSites: (companyId) => createSitesSource(api, teamId, companyId),
    createCustomerPrices: (companyId) =>
      createCustomerPricesSource(api, teamId, companyId),
    createCompanyPicker: deps.createCompanyPicker,
  };
}

import { useCrmCompanyPickerSearch } from '@app/features/crm/crm-search';
import type { ResultError } from '@core/util/result';
import { isCrmCompanyEntity } from '@entity';
import { useCurrentTeamQuery } from '@queries/team/teams';
import { err } from 'neverthrow';
import type {
  InvoicingApi,
  InvoicingCall,
  InvoicingErrorCode,
} from './context/invoicing-api';
import type { InvoicingContext } from './context/invoicing-context';
import type { CompanyRef } from './core/types';
import { createInvoicingContextFromApi } from './queries/create-context';

/**
 * The production composition root for Billing. Everything here is real
 * except the transport: each `InvoicingApi` method below is the one place to
 * wire the invoicing GraphQL operation, and until it is wired it fails with
 * `UNAVAILABLE`, which the views show as a load or save failure. There is no
 * in-memory fallback; the test api lives under `tests/`.
 */

function transportNotWired<T>(operation: string): InvoicingCall<T> {
  const error: ResultError<InvoicingErrorCode> = {
    code: 'UNAVAILABLE',
    message: `Invoicing transport not wired: ${operation}`,
  };
  return Promise.resolve(err([error]));
}

/** The invoicing service over GraphQL. */
export function createInvoicingApi(): InvoicingApi {
  return {
    // WIRE GRAPHQL: invoicing access query.
    getAccess: () => transportNotWired('getAccess'),
    // WIRE GRAPHQL: invoicing settings query.
    getSettings: () => transportNotWired('getSettings'),
    // WIRE GRAPHQL: save settings mutation.
    saveSettings: () => transportNotWired('saveSettings'),
    // WIRE GRAPHQL: tax rates query.
    listTaxRates: () => transportNotWired('listTaxRates'),
    // WIRE GRAPHQL: create tax rate mutation.
    createTaxRate: () => transportNotWired('createTaxRate'),
    // WIRE GRAPHQL: update tax rate mutation.
    updateTaxRate: () => transportNotWired('updateTaxRate'),
    // WIRE GRAPHQL: delete tax rate mutation.
    deleteTaxRate: () => transportNotWired('deleteTaxRate'),
    // WIRE GRAPHQL: products query (archived included).
    listProducts: () => transportNotWired('listProducts'),
    // WIRE GRAPHQL: create product mutation.
    createProduct: () => transportNotWired('createProduct'),
    // WIRE GRAPHQL: update product mutation.
    updateProduct: () => transportNotWired('updateProduct'),
    // WIRE GRAPHQL: archive / restore product mutation.
    setProductArchived: () => transportNotWired('setProductArchived'),
    // WIRE GRAPHQL: customers query.
    listCustomers: () => transportNotWired('listCustomers'),
    // WIRE GRAPHQL: customer query by company id.
    getCustomer: () => transportNotWired('getCustomer'),
    // WIRE GRAPHQL: set up billing for a company mutation.
    createCustomer: () => transportNotWired('createCustomer'),
    // WIRE GRAPHQL: update billing profile mutation.
    updateCustomer: () => transportNotWired('updateCustomer'),
    // WIRE GRAPHQL: customer sites query.
    listSites: () => transportNotWired('listSites'),
    // WIRE GRAPHQL: create site mutation.
    createSite: () => transportNotWired('createSite'),
    // WIRE GRAPHQL: update site mutation.
    updateSite: () => transportNotWired('updateSite'),
    // WIRE GRAPHQL: delete site mutation.
    deleteSite: () => transportNotWired('deleteSite'),
    // WIRE GRAPHQL: customer prices query.
    listCustomerPrices: () => transportNotWired('listCustomerPrices'),
    // WIRE GRAPHQL: set customer price mutation.
    setCustomerPrice: () => transportNotWired('setCustomerPrice'),
    // WIRE GRAPHQL: clear customer price mutation.
    clearCustomerPrice: () => transportNotWired('clearCustomerPrice'),
  };
}

/** Built once per mounted Billing view, under its owner. */
export function createProductionInvoicingContext(): InvoicingContext {
  const team = useCurrentTeamQuery();
  const api = createInvoicingApi();
  return createInvoicingContextFromApi({
    api,
    teamId: () => (team.isSuccess ? team.data?.team.id : undefined),
    createCompanyPicker: (search) => {
      const source = useCrmCompanyPickerSearch(search);
      return {
        companies: () =>
          source.companies().flatMap((entity): CompanyRef[] =>
            isCrmCompanyEntity(entity)
              ? [
                  {
                    id: entity.id,
                    name: entity.name,
                    domain: entity.domains[0]?.domain,
                  },
                ]
              : []
          ),
        isLoading: source.isLoading,
        isError: () => source.error() !== undefined,
      };
    },
  });
}

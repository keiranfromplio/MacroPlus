import { throwOnErr } from '@core/util/result';
import {
  type QueryClient,
  queryOptions,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InvoicingApi } from '../context/invoicing-api';
import type {
  CustomerPricesSource,
  CustomerSource,
  CustomersSource,
  SitesSource,
} from '../context/sources';
import { invoicingKeys } from './keys';
import { createWrite, readOf } from './source-helpers';

function customersQueryOptions(api: InvoicingApi, teamId: string | undefined) {
  return queryOptions({
    queryKey: invoicingKeys.customers(teamId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listCustomers({ signal })),
    enabled: teamId !== undefined,
  });
}

function customerQueryOptions(
  api: InvoicingApi,
  teamId: string | undefined,
  companyId: string
) {
  return queryOptions({
    queryKey: invoicingKeys.customer(teamId, companyId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.getCustomer(companyId, { signal })),
    enabled: teamId !== undefined,
  });
}

function sitesQueryOptions(
  api: InvoicingApi,
  teamId: string | undefined,
  companyId: string
) {
  return queryOptions({
    queryKey: invoicingKeys.sites(teamId, companyId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listSites(companyId, { signal })),
    enabled: teamId !== undefined,
  });
}

function customerPricesQueryOptions(
  api: InvoicingApi,
  teamId: string | undefined,
  companyId: string
) {
  return queryOptions({
    queryKey: invoicingKeys.customerPrices(teamId, companyId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listCustomerPrices(companyId, { signal })),
    enabled: teamId !== undefined,
  });
}

type CompanyScope = { team: string | undefined; companyId: string };

export function createCustomersSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>
): CustomersSource {
  const query = useQuery(() => customersQueryOptions(api, teamId()));
  return {
    customers: readOf(query),
    create: createWrite(
      teamId,
      (_team, { companyId, input }) => api.createCustomer(companyId, input),
      async (client, team, customer) => {
        client.setQueryData(
          invoicingKeys.customer(team, customer.companyId).queryKey,
          customer
        );
        await client.invalidateQueries({
          queryKey: invoicingKeys.customers(team).queryKey,
        });
      }
    ),
  };
}

export function createCustomerSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>,
  companyId: Accessor<string>
): CustomerSource {
  const query = useQuery(() =>
    customerQueryOptions(api, teamId(), companyId())
  );
  const scope = (): CompanyScope => ({
    team: teamId(),
    companyId: companyId(),
  });
  return {
    customer: readOf(query),
    save: createWrite(
      scope,
      ({ companyId: company }, input) => api.updateCustomer(company, input),
      async (client, { team, companyId: company }, customer) => {
        client.setQueryData(
          invoicingKeys.customer(team, company).queryKey,
          customer
        );
        await client.invalidateQueries({
          queryKey: invoicingKeys.customers(team).queryKey,
        });
      }
    ),
  };
}

export function createSitesSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>,
  companyId: Accessor<string>
): SitesSource {
  const query = useQuery(() => sitesQueryOptions(api, teamId(), companyId()));
  const scope = (): CompanyScope => ({
    team: teamId(),
    companyId: companyId(),
  });
  const refresh = async (
    client: QueryClient,
    { team, companyId: company }: CompanyScope
  ) => {
    await client.invalidateQueries({
      queryKey: invoicingKeys.sites(team, company).queryKey,
    });
  };
  return {
    sites: readOf(query),
    create: createWrite(
      scope,
      ({ companyId: company }, input) => api.createSite(company, input),
      refresh
    ),
    update: createWrite(
      scope,
      ({ companyId: company }, { id, input }) =>
        api.updateSite(company, id, input),
      refresh
    ),
    remove: createWrite(
      scope,
      ({ companyId: company }, siteId) => api.deleteSite(company, siteId),
      refresh
    ),
  };
}

export function createCustomerPricesSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>,
  companyId: Accessor<string>
): CustomerPricesSource {
  const query = useQuery(() =>
    customerPricesQueryOptions(api, teamId(), companyId())
  );
  const scope = (): CompanyScope => ({
    team: teamId(),
    companyId: companyId(),
  });
  const refresh = async (
    client: QueryClient,
    { team, companyId: company }: CompanyScope
  ) => {
    await client.invalidateQueries({
      queryKey: invoicingKeys.customerPrices(team, company).queryKey,
    });
  };
  return {
    prices: readOf(query),
    set: createWrite(
      scope,
      ({ companyId: company }, { productId, priceMinor }) =>
        api.setCustomerPrice(company, productId, priceMinor),
      refresh
    ),
    clear: createWrite(
      scope,
      ({ companyId: company }, productId) =>
        api.clearCustomerPrice(company, productId),
      refresh
    ),
  };
}

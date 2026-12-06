import { throwOnErr } from '@core/util/result';
import {
  infiniteQueryOptions,
  type QueryClient,
  queryOptions,
  useInfiniteQuery,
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
import type { Customer, CustomerPrice, CustomerSite } from '../core/types';
import { invoicingKeys } from './keys';
import { replaceInAllPages } from './pages';
import {
  createWrite,
  listOf,
  nextCursorOf,
  readOf,
  removeFrom,
  replaceIn,
} from './source-helpers';

/**
 * The customers narrowed to `search` on the server. While a new term loads,
 * the previous term's rows stay on screen, but never another team's.
 */
function customersQueryOptions(
  api: InvoicingApi,
  teamId: string | undefined,
  search: string
) {
  return infiniteQueryOptions({
    queryKey: invoicingKeys.customers(teamId)._ctx.search(search).queryKey,
    queryFn: async ({ signal, pageParam }) =>
      await throwOnErr(() =>
        api.listCustomers({ signal, after: pageParam, search })
      ),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: nextCursorOf<Customer>,
    placeholderData: (previous, previousQuery) =>
      previousQuery?.queryKey[2] === teamId ? previous : undefined,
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
  teamId: Accessor<string | undefined>,
  search: Accessor<string>
): CustomersSource {
  const query = useInfiniteQuery(() =>
    customersQueryOptions(api, teamId(), search().trim())
  );
  return {
    customers: listOf(query),
    // A new profile joins the newest-first list at a page only the server
    // knows, so the list reads again; the company page takes the reply.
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
      (client, { team, companyId: company }, customer) => {
        client.setQueryData(
          invoicingKeys.customer(team, company).queryKey,
          customer
        );
        replaceInAllPages(
          client,
          invoicingKeys.customers(team).queryKey,
          customer,
          (item) => item.companyId === customer.companyId
        );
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
  const key = ({ team, companyId: company }: CompanyScope) =>
    invoicingKeys.sites(team, company).queryKey;
  // A new site's place in the name order is read again; a change or delete
  // patches the list.
  return {
    sites: readOf(query),
    create: createWrite(
      scope,
      ({ companyId: company }, input) => api.createSite(company, input),
      async (client: QueryClient, siteScope) => {
        await client.invalidateQueries({ queryKey: key(siteScope) });
      }
    ),
    update: createWrite(
      scope,
      ({ companyId: company }, { id, input }) =>
        api.updateSite(company, id, input),
      (client, siteScope, site) => {
        replaceIn(
          client,
          key(siteScope),
          site,
          (item: CustomerSite) => item.id === site.id
        );
      }
    ),
    remove: createWrite(
      scope,
      ({ companyId: company }, siteId) => api.deleteSite(company, siteId),
      (client, siteScope, _output, siteId) => {
        removeFrom(
          client,
          key(siteScope),
          (item: CustomerSite) => item.id === siteId
        );
      }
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
  const key = ({ team, companyId: company }: CompanyScope) =>
    invoicingKeys.customerPrices(team, company).queryKey;
  // A customer holds one price per product, so the reply replaces that
  // product's price, or joins the list when it had none.
  return {
    prices: readOf(query),
    set: createWrite(
      scope,
      ({ companyId: company }, { productId, priceMinor }) =>
        api.setCustomerPrice(company, productId, priceMinor),
      (client, priceScope, price) => {
        client.setQueryData<CustomerPrice[]>(key(priceScope), (prices) =>
          prices
            ? [
                ...prices.filter((item) => item.productId !== price.productId),
                price,
              ]
            : prices
        );
      }
    ),
    clear: createWrite(
      scope,
      ({ companyId: company }, productId) =>
        api.clearCustomerPrice(company, productId),
      (client, priceScope, _output, productId) => {
        removeFrom(
          client,
          key(priceScope),
          (item: CustomerPrice) => item.productId === productId
        );
      }
    ),
  };
}

import { throwOnErr } from '@core/util/result';
import {
  type QueryClient,
  queryOptions,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InvoicingApi } from '../context/invoicing-api';
import type { ProductsSource } from '../context/sources';
import { invoicingKeys } from './keys';
import { createWrite, readOf } from './source-helpers';

function productsQueryOptions(api: InvoicingApi, teamId: string | undefined) {
  return queryOptions({
    queryKey: invoicingKeys.products(teamId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listProducts({ signal })),
    enabled: teamId !== undefined,
  });
}

export function createProductsSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>
): ProductsSource {
  const query = useQuery(() => productsQueryOptions(api, teamId()));
  const refresh = async (client: QueryClient, team: string | undefined) => {
    await client.invalidateQueries({
      queryKey: invoicingKeys.products(team).queryKey,
    });
  };
  return {
    products: readOf(query),
    create: createWrite(
      teamId,
      (_team, input) => api.createProduct(input),
      refresh
    ),
    update: createWrite(
      teamId,
      (_team, { id, input }) => api.updateProduct(id, input),
      refresh
    ),
    setArchived: createWrite(
      teamId,
      (_team, { id, archived }) => api.setProductArchived(id, archived),
      refresh
    ),
  };
}

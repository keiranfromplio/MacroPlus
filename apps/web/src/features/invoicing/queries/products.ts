import { throwOnErr } from '@core/util/result';
import {
  infiniteQueryOptions,
  type QueryClient,
  useInfiniteQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InvoicingApi } from '../context/invoicing-api';
import type { ProductsSource } from '../context/sources';
import type { Product } from '../core/types';
import { invoicingKeys } from './keys';
import {
  createWrite,
  listOf,
  nextCursorOf,
  replaceInPages,
} from './source-helpers';

function productsQueryOptions(api: InvoicingApi, teamId: string | undefined) {
  return infiniteQueryOptions({
    queryKey: invoicingKeys.products(teamId).queryKey,
    queryFn: async ({ signal, pageParam }) =>
      await throwOnErr(() => api.listProducts({ signal, after: pageParam })),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: nextCursorOf<Product>,
    enabled: teamId !== undefined,
  });
}

export function createProductsSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>
): ProductsSource {
  const query = useInfiniteQuery(() => productsQueryOptions(api, teamId()));
  // Only the server knows which page a new product sorts into, so a create
  // reads the list again; a change puts the returned product in its place.
  const reload = async (client: QueryClient, team: string | undefined) => {
    await client.invalidateQueries({
      queryKey: invoicingKeys.products(team).queryKey,
    });
  };
  const replace = (
    client: QueryClient,
    team: string | undefined,
    product: Product
  ) => {
    replaceInPages(
      client,
      invoicingKeys.products(team).queryKey,
      product,
      (item) => item.id === product.id
    );
  };
  return {
    products: listOf(query),
    create: createWrite(
      teamId,
      (_team, input) => api.createProduct(input),
      reload
    ),
    update: createWrite(
      teamId,
      (_team, { id, input }) => api.updateProduct(id, input),
      replace
    ),
    setArchived: createWrite(
      teamId,
      (_team, { id, archived }) => api.setProductArchived(id, archived),
      replace
    ),
  };
}

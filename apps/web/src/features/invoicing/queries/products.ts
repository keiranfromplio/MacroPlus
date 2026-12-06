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
import { replaceInAllPages } from './pages';
import { createWrite, listOf, nextCursorOf } from './source-helpers';

/**
 * The catalogue narrowed to `search` on the server, one keyset page at a
 * time. While a new term loads, the previous term's rows stay on screen, but
 * never another team's.
 */
function productsQueryOptions(
  api: InvoicingApi,
  teamId: string | undefined,
  search: string
) {
  return infiniteQueryOptions({
    queryKey: invoicingKeys.products(teamId)._ctx.search(search).queryKey,
    queryFn: async ({ signal, pageParam }) =>
      await throwOnErr(() =>
        api.listProducts({ signal, after: pageParam, search })
      ),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: nextCursorOf<Product>,
    placeholderData: (previous, previousQuery) =>
      previousQuery?.queryKey[2] === teamId ? previous : undefined,
    enabled: teamId !== undefined,
  });
}

export function createProductsSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>,
  search: Accessor<string>
): ProductsSource {
  const query = useInfiniteQuery(() =>
    productsQueryOptions(api, teamId(), search().trim())
  );
  // Only the server knows which page a new product sorts into, so a create
  // reads the lists again; a change puts the returned product in its place in
  // every search that holds it.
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
    replaceInAllPages(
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

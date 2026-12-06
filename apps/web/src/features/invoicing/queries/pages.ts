import type { QueryClient, QueryKey } from '@tanstack/solid-query';
import type { PagedData } from './source-helpers';

/**
 * Put a returned record in place of the one with the same key in every cached
 * page list under `queryKey`, such as each search of one catalogue, so a
 * write shows without reading any of them again (FE-58).
 */
export function replaceInAllPages<T>(
  client: QueryClient,
  queryKey: QueryKey,
  record: T,
  sameRecord: (item: T) => boolean
) {
  client.setQueriesData<PagedData<T>>({ queryKey }, (data) =>
    data
      ? {
          ...data,
          pages: data.pages.map((page) => ({
            ...page,
            items: page.items.map((item) => (sameRecord(item) ? record : item)),
          })),
        }
      : data
  );
}

/** Drop the record a delete removed from every cached page list under `queryKey`. */
export function removeFromAllPages<T>(
  client: QueryClient,
  queryKey: QueryKey,
  removed: (item: T) => boolean
) {
  client.setQueriesData<PagedData<T>>({ queryKey }, (data) =>
    data
      ? {
          ...data,
          pages: data.pages.map((page) => ({
            ...page,
            items: page.items.filter((item) => !removed(item)),
          })),
        }
      : data
  );
}

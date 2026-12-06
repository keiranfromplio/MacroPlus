import { catchToResult, type ResultError, throwOnErr } from '@core/util/result';
import { queryReadyGate } from '@queries/gate';
import {
  type InfiniteData,
  type QueryClient,
  type QueryKey,
  type UseInfiniteQueryResult,
  type UseQueryResult,
  useMutation,
  useQueryClient,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { match } from 'ts-pattern';
import type { InvoicingCall, InvoicingPage } from '../context/invoicing-api';
import type {
  InvoicingFailure,
  InvoicingList,
  InvoicingRead,
  InvoicingWrite,
} from '../context/sources';

/** Transport error codes mapped to the failures the feature words. */
export function failureOf(errors: ResultError[]): InvoicingFailure {
  const code = errors[0]?.code;
  return {
    kind: match(code)
      .with('FORBIDDEN', () => 'forbidden' as const)
      .with('NOT_FOUND', () => 'not-found' as const)
      .with('CONFLICT', () => 'conflict' as const)
      .with('INVALID', () => 'invalid' as const)
      .otherwise(() => 'unavailable' as const),
  };
}

/**
 * A TanStack query as a feature read. `data` stays undefined until a value is
 * readable, so reading it never suspends and a refetch error keeps the cached
 * value on screen.
 */
export function readOf<T>(query: UseQueryResult<T>): InvoicingRead<T> {
  return {
    data: () => (queryReadyGate(query) ? query.data : undefined),
    isPending: () => query.isPending,
    isError: () => query.isError,
    refetch: () => query.refetch(),
  };
}

/** The pages of a list read so far. */
export type PagedData<T> = InfiniteData<InvoicingPage<T>, unknown>;

/** The cursor of the page after `page`, for `getNextPageParam`. */
export function nextCursorOf<T>(page: InvoicingPage<T>): string | undefined {
  return page.nextCursor ?? undefined;
}

/** An infinite TanStack query of pages as a feature list, flattened in order. */
export function listOf<T>(
  query: UseInfiniteQueryResult<PagedData<T>>
): InvoicingList<T> {
  return {
    data: () =>
      queryReadyGate(query)
        ? query.data?.pages.flatMap((page) => page.items)
        : undefined,
    isPending: () => query.isPending,
    isError: () => query.isError,
    refetch: () => query.refetch(),
    more: {
      hasMore: () => query.hasNextPage,
      isLoading: () => query.isFetchingNextPage,
      load: () => query.fetchNextPage(),
    },
  };
}

/**
 * Put a returned record in place of the one with the same key in a cached
 * list, so a write shows without reading the list again (FE-58). A list
 * that does not hold it is left alone.
 */
export function replaceIn<T>(
  client: QueryClient,
  queryKey: QueryKey,
  record: T,
  sameRecord: (item: T) => boolean
) {
  client.setQueryData<T[]>(queryKey, (items) =>
    items?.map((item) => (sameRecord(item) ? record : item))
  );
}

/** {@link replaceIn} for a paged list. */
export function replaceInPages<T>(
  client: QueryClient,
  queryKey: QueryKey,
  record: T,
  sameRecord: (item: T) => boolean
) {
  client.setQueryData<PagedData<T>>(queryKey, (data) =>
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

/** Drop the record a delete removed from a cached list. */
export function removeFrom<T>(
  client: QueryClient,
  queryKey: QueryKey,
  removed: (item: T) => boolean
) {
  client.setQueryData<T[]>(queryKey, (items) =>
    items?.filter((item) => !removed(item))
  );
}

/**
 * A mutation as a feature write. `scope` (the team, and the company a company
 * page shows) is read once when the write starts and travels with it, so the
 * call and the refresh after it target what was shown when the person acted,
 * even if the view has since moved on.
 */
export function createWrite<Scope, Input, Output>(
  scope: Accessor<Scope>,
  call: (scope: Scope, input: Input) => InvoicingCall<Output>,
  refresh: (
    client: QueryClient,
    scope: Scope,
    output: Output,
    input: Input
  ) => unknown
): InvoicingWrite<Input, Output> {
  type Variables = { scope: Scope; input: Input };
  const client = useQueryClient();
  const mutation = useMutation(() => ({
    mutationFn: async (variables: Variables) =>
      await throwOnErr(() => call(variables.scope, variables.input)),
    onSuccess: async (output: Output, variables: Variables) => {
      await refresh(client, variables.scope, output, variables.input);
    },
  }));

  return {
    isPending: () => mutation.isPending,
    run: async (input) => {
      const result = await catchToResult(() =>
        mutation.mutateAsync({ scope: scope(), input })
      );
      return result.mapErr(failureOf);
    },
  };
}

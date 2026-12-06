import { catchToResult, type ResultError, throwOnErr } from '@core/util/result';
import { queryReadyGate } from '@queries/gate';
import {
  type QueryClient,
  type UseQueryResult,
  useMutation,
  useQueryClient,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { match } from 'ts-pattern';
import type { InvoicingCall } from '../context/invoicing-api';
import type {
  InvoicingFailure,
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

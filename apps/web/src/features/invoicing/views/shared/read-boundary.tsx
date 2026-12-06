import { type Accessor, createMemo, type JSX, Match, Switch } from 'solid-js';
import { BillingError, BillingLoading } from '../../components/list-state';
import type { ReadView } from '../../primitives/read-state';

/**
 * The loading, failed and loaded states of one read. Children render once
 * the data is there and read it through an accessor, so a refresh updates
 * them in place instead of rebuilding them.
 */
export function ReadBoundary<T>(props: {
  view: ReadView<T>;
  onRetry(): void;
  children(data: Accessor<T>): JSX.Element;
}) {
  const state = createMemo(() => props.view.t);
  const data = () => {
    const view = props.view;
    if (view.t !== 'ready') throw new Error('Read is not loaded');
    return view.data;
  };
  return (
    <Switch>
      <Match when={state() === 'loading'}>
        <BillingLoading />
      </Match>
      <Match when={state() === 'error'}>
        <BillingError onRetry={props.onRetry} />
      </Match>
      <Match when={state() === 'ready'}>{props.children(data)}</Match>
    </Switch>
  );
}

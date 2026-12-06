import { ListSkeleton } from '@app/components/view-shell/ListSkeleton';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, EmptyStatePanel } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import type { InvoicingMore } from '../context/sources';

/** Placeholder rows while the first load is under way. */
export function BillingLoading(props: { rows?: number }) {
  return (
    <ListSkeleton.Root
      label={t('invoicing.loading')}
      class="w-full overflow-hidden py-1"
    >
      <For each={Array.from({ length: props.rows ?? 6 })}>
        {() => (
          <ListSkeleton.Row class="h-10 gap-2">
            <ListSkeleton.Bar class="w-40 max-w-full" />
            <ListSkeleton.Bar class="ml-auto w-16" />
          </ListSkeleton.Row>
        )}
      </For>
    </ListSkeleton.Root>
  );
}

export function BillingError(props: { onRetry(): void; title?: string }) {
  return (
    <EmptyStatePanel
      centered
      topSpacerClass="grow-[0.5] basis-0 mobile:basis-0"
      title={props.title ?? t('invoicing.loadFailed')}
      primaryAction={{ label: t('invoicing.retry'), onClick: props.onRetry }}
    />
  );
}

export function BillingEmpty(props: {
  title: string;
  description?: JSX.Element;
  action?: { label: string; onClick(): void };
}) {
  return (
    <EmptyStatePanel
      centered
      topSpacerClass="grow-[0.5] basis-0 mobile:basis-0"
      title={props.title}
      description={props.description}
      primaryAction={props.action}
    />
  );
}

/** Loads a list's next page while the server has one. */
export function LoadMore(props: { more: InvoicingMore }) {
  return (
    <Show when={props.more.hasMore()}>
      <div class="flex justify-center p-3">
        <Button
          variant="secondary"
          disabled={props.more.isLoading()}
          onClick={() =>
            fireAndForget(props.more.load(), 'invoicing.list.load-more')
          }
        >
          {t('invoicing.loadMore')}
        </Button>
      </div>
    </Show>
  );
}

/** Says editing happens on a computer; shown on touch devices. */
export function ReadOnlyNotice() {
  return (
    <p class="rounded-lg bg-control px-3 py-2 text-sm text-ink-muted">
      {t('invoicing.readOnlyOnTouch')}
    </p>
  );
}

/** A save refused by the service, shown inside a form. */
export function FormFailure(props: { message: string }) {
  return (
    <p role="alert" class="text-sm text-failure">
      {props.message}
    </p>
  );
}

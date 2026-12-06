import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { For, type JSX, Match, Switch } from 'solid-js';
import { InvoiceRow } from '../../components/invoice-rows';
import { BillingEmpty, LoadMore } from '../../components/list-state';
import type { InvoicesPage } from '../../primitives/invoices-page';
import { ReadBoundary } from './read-boundary';

/**
 * Invoices a page at a time. `toolbar` holds the filters (desktop and the
 * Invoices tab only) and `action` a create control (desktop only).
 */
export function InvoicesList(props: {
  page: InvoicesPage;
  showCustomer: boolean;
  onOpen(invoiceId: string): void;
  toolbar?: JSX.Element;
  action?: JSX.Element;
  emptyTitle?: string;
}) {
  usePending('invoicing.invoices', () => props.page.list().t === 'loading');
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="flex flex-wrap items-end gap-2 px-3">
        <div class="flex min-w-0 flex-1 flex-wrap items-end gap-2">
          {props.toolbar}
        </div>
        {props.action}
      </div>
      <ReadBoundary view={props.page.list()} onRetry={props.page.refetch}>
        {(invoices) => (
          <Switch>
            <Match when={invoices().length === 0}>
              <BillingEmpty
                title={props.emptyTitle ?? t('invoicing.invoicesEmpty')}
              />
            </Match>
            <Match when>
              <div class="min-h-0 flex-1 overflow-y-auto">
                <For each={invoices()}>
                  {(invoice) => (
                    <InvoiceRow
                      invoice={invoice}
                      showCustomer={props.showCustomer}
                      onOpen={() => props.onOpen(invoice.id)}
                    />
                  )}
                </For>
                <LoadMore more={props.page.more} />
              </div>
            </Match>
          </Switch>
        )}
      </ReadBoundary>
    </div>
  );
}

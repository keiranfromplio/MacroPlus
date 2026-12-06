import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { Button } from '@ui';
import { Match, Switch } from 'solid-js';
import { BillingError, BillingLoading } from '../../components/list-state';
import { createInvoicePage } from '../../primitives/invoice-editor';
import {
  InvoiceActivity,
  InvoiceFacts,
  InvoiceReadOnlyLines,
} from '../shared/invoice-detail';

/** One invoice on a touch device: read-only. */
export function MobileInvoiceView(props: {
  invoiceId: string;
  onClose(): void;
}) {
  const page = createInvoicePage(() => props.invoiceId);
  usePending('invoicing.invoice', () => page.view().t === 'loading');
  const events = () => {
    const view = page.events();
    return view.t === 'ready' ? view.data : [];
  };
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="px-3">
        <Button variant="ghost" size="sm" onClick={props.onClose}>
          {t('invoicing.backToInvoices')}
        </Button>
      </div>
      <div class="min-h-0 flex-1 overflow-y-auto">
        <Switch>
          <Match when={page.view().t === 'loading'}>
            <BillingLoading />
          </Match>
          <Match when={page.view().t === 'error'}>
            <BillingError onRetry={page.refetch} />
          </Match>
          <Match when>
            {(() => {
              const view = page.view();
              if (view.t !== 'ready') return null;
              return (
                <>
                  <InvoiceFacts data={view.data} />
                  <InvoiceReadOnlyLines data={view.data} />
                  <InvoiceActivity events={events()} />
                </>
              );
            })()}
          </Match>
        </Switch>
      </div>
    </div>
  );
}

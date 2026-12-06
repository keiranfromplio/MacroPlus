import { TraceFlow } from '@app/observability/flow';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Show } from 'solid-js';
import { InvoicingProvider } from './context/invoicing-context';
import type { BillingNavigation } from './core/navigation';
import { createProductionInvoicingContext } from './invoicing-adapter';
import { BillingView } from './views/billing-view';
import { MobileBillingView } from './views/mobile/billing-view';

/**
 * Billing's entry: builds the production capabilities once and holds the one
 * device switch. Computers get the editable views; touch devices get the
 * read-only ones under `views/mobile`.
 */
export function Invoicing(props: { nav: BillingNavigation }) {
  const context = createProductionInvoicingContext();
  return (
    <InvoicingProvider value={context}>
      <TraceFlow
        name="invoicing.view"
        key={() =>
          [
            props.nav.tab,
            props.nav.customerId ?? '',
            props.nav.customerId ? props.nav.section : '',
            props.nav.invoiceId ?? '',
          ].join(':')
        }
        attributes={{ tab: props.nav.tab }}
      >
        <Show when={isTouchDevice()} fallback={<BillingView nav={props.nav} />}>
          <MobileBillingView nav={props.nav} />
        </Show>
      </TraceFlow>
    </InvoicingProvider>
  );
}

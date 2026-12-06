import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { Button } from '@ui';
import { createMemo, Match, Show, Switch, untrack } from 'solid-js';
import {
  BillingEmpty,
  BillingError,
  BillingLoading,
} from '../components/list-state';
import { CustomerSectionTabs } from '../components/tab-bar';
import type { BillingNavigation } from '../core/navigation';
import { createCustomerPage } from '../primitives/customer-page';
import { CustomerInvoices } from './customer-invoices';
import { CustomerOverview } from './customer-overview';
import { CustomerRecurring } from './customer-recurring';
import { CustomerSites } from './customer-sites';
import { CustomerPrices } from './shared/customer-prices';

/** One customer on a computer: Overview, Sites, Recurring services, Invoices and Prices. */
export function CustomerView(props: {
  companyId: string;
  nav: BillingNavigation;
}) {
  const page = createCustomerPage(() => props.companyId);
  usePending('invoicing.customer', () => page.view().t === 'loading');
  // The form starts from the profile as first loaded; a later refresh must
  // not replace what is being typed.
  const loaded = createMemo(() => page.view().t === 'ready');
  const snapshot = () => {
    const current = untrack(page.view);
    return current.t === 'ready' ? current.customer : undefined;
  };
  const name = () => {
    const current = page.view();
    return current.t === 'ready' ? current.customer.companyName : '';
  };
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="flex flex-wrap items-center gap-3 px-3">
        <Button variant="ghost" size="sm" onClick={props.nav.closeCustomer}>
          {t('invoicing.backToCustomers')}
        </Button>
        <h2 class="min-w-0 flex-1 truncate text-base font-medium text-ink">
          {name()}
        </h2>
        <CustomerSectionTabs
          value={props.nav.section}
          onChange={props.nav.openSection}
        />
      </div>
      <Switch>
        <Match when={page.view().t === 'loading'}>
          <BillingLoading />
        </Match>
        <Match when={page.view().t === 'error'}>
          <BillingError onRetry={page.retry} />
        </Match>
        <Match when={page.view().t === 'missing'}>
          <BillingEmpty title={t('invoicing.customerMissing')} />
        </Match>
        <Match when={loaded()}>
          <Switch>
            <Match when={props.nav.section === 'overview'}>
              <Show when={snapshot()}>
                {(customer) => <CustomerOverview customer={customer()} />}
              </Show>
            </Match>
            <Match when={props.nav.section === 'sites'}>
              <CustomerSites companyId={props.companyId} />
            </Match>
            <Match when={props.nav.section === 'recurring'}>
              <CustomerRecurring companyId={props.companyId} />
            </Match>
            <Match when={props.nav.section === 'invoices'}>
              <CustomerInvoices
                companyId={props.companyId}
                onOpen={props.nav.openInvoice}
              />
            </Match>
            <Match when={props.nav.section === 'prices'}>
              <CustomerPrices companyId={props.companyId} editable />
            </Match>
          </Switch>
        </Match>
      </Switch>
    </div>
  );
}

import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { Button } from '@ui';
import { Match, Switch } from 'solid-js';
import { statusLabel } from '../../components/labels';
import {
  BillingEmpty,
  BillingError,
  BillingLoading,
} from '../../components/list-state';
import { DetailRow } from '../../components/rows';
import { CustomerSectionPills } from '../../components/tab-bar';
import type { BillingNavigation } from '../../core/navigation';
import type { Customer } from '../../core/types';
import { createCustomerPage } from '../../primitives/customer-page';
import { createRecurringPage } from '../../primitives/recurring-page';
import { createSitesPage } from '../../primitives/sites-page';
import { CustomerPrices } from '../shared/customer-prices';
import { RecurringList } from '../shared/recurring-list';
import { SitesList } from '../shared/sites-list';
import { MobileCustomerInvoices } from './invoices-view';

function Overview(props: { customer: Customer }) {
  const none = () => t('invoicing.notSet');
  const text = (value: string) => (value === '' ? none() : value);
  return (
    <div>
      <DetailRow
        label={t('invoicing.billingEmailsTo')}
        value={text(props.customer.billingEmailsTo.join(', '))}
      />
      <DetailRow
        label={t('invoicing.billingEmailsCc')}
        value={text(props.customer.billingEmailsCc.join(', '))}
      />
      <DetailRow
        label={t('invoicing.address')}
        value={text(props.customer.address)}
      />
      <DetailRow
        label={t('invoicing.taxNumber')}
        value={text(props.customer.taxNumber)}
      />
      <DetailRow
        label={t('invoicing.dueDayOverride')}
        value={
          props.customer.dueDayOverride === null
            ? none()
            : String(props.customer.dueDayOverride)
        }
      />
      <DetailRow
        label={t('invoicing.invoicePerSite')}
        value={
          props.customer.invoicePerSite ? t('invoicing.yes') : t('invoicing.no')
        }
      />
      <DetailRow
        label={t('invoicing.status')}
        value={statusLabel(props.customer.status)}
      />
    </div>
  );
}

function Sites(props: { companyId: string }) {
  const page = createSitesPage(() => props.companyId);
  return <SitesList page={page} />;
}

function Recurring(props: { companyId: string }) {
  return <RecurringList page={createRecurringPage(() => props.companyId)} />;
}

/** One customer on a touch device: read-only Overview, Sites and Prices. */
export function MobileCustomerView(props: {
  companyId: string;
  nav: BillingNavigation;
}) {
  const page = createCustomerPage(() => props.companyId);
  usePending('invoicing.customer', () => page.view().t === 'loading');
  const ready = () => {
    const current = page.view();
    return current.t === 'ready' ? { customer: current.customer } : undefined;
  };
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="flex items-center gap-3 px-3">
        <Button variant="ghost" size="sm" onClick={props.nav.closeCustomer}>
          {t('invoicing.backToCustomers')}
        </Button>
        <h2 class="min-w-0 flex-1 truncate text-base font-medium text-ink">
          {ready()?.customer.companyName}
        </h2>
      </div>
      <CustomerSectionPills
        value={props.nav.section}
        onChange={props.nav.openSection}
      />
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
        <Match when={ready()}>
          {(current) => (
            <Switch>
              <Match when={props.nav.section === 'overview'}>
                <Overview customer={current().customer} />
              </Match>
              <Match when={props.nav.section === 'sites'}>
                <Sites companyId={props.companyId} />
              </Match>
              <Match when={props.nav.section === 'recurring'}>
                <Recurring companyId={props.companyId} />
              </Match>
              <Match when={props.nav.section === 'invoices'}>
                <MobileCustomerInvoices
                  companyId={props.companyId}
                  onOpen={props.nav.openInvoice}
                />
              </Match>
              <Match when={props.nav.section === 'prices'}>
                <CustomerPrices companyId={props.companyId} />
              </Match>
            </Switch>
          )}
        </Match>
      </Switch>
    </div>
  );
}

import { t } from '@app/lib/i18n';
import { MobileHeader } from '@components/app/mobile-header/mobile-header';
import { Match, Show, Switch } from 'solid-js';
import { ReadOnlyNotice } from '../../components/list-state';
import { BillingPills } from '../../components/tab-bar';
import type { BillingNavigation } from '../../core/navigation';
import { createCustomersPage } from '../../primitives/customers-page';
import { createProductsPage } from '../../primitives/products-page';
import { BillingGate } from '../shared/billing-gate';
import { CustomersList } from '../shared/customers-list';
import { EnabledGate } from '../shared/enabled-gate';
import { ProductsList } from '../shared/products-list';
import { MobileCustomerView } from './customer-view';
import { MobileInvoiceView } from './invoice-view';
import { MobileInvoicesView } from './invoices-view';
import { MobileSettingsView } from './settings-view';

function CustomersTab(props: { onOpen(companyId: string): void }) {
  return <CustomersList page={createCustomersPage()} onOpen={props.onOpen} />;
}

function ProductsTab() {
  return <ProductsList page={createProductsPage()} />;
}

/**
 * Billing on a touch device: the same lists and details, read-only, with a
 * note that editing is on a computer.
 */
export function MobileBillingView(props: { nav: BillingNavigation }) {
  return (
    <>
      <MobileHeader>
        <MobileHeader.Title label={t('invoicing.title')} />
      </MobileHeader>
      <div class="flex size-full min-h-0 flex-col gap-3 pt-(--mobile-content-inset-top) pb-(--mobile-content-inset-bottom)">
        <BillingPills value={props.nav.tab} onChange={props.nav.openTab} />
        <div class="px-3">
          <ReadOnlyNotice />
        </div>
        <BillingGate>
          {(access) => (
            <Switch>
              <Match when={props.nav.tab === 'customers'}>
                <EnabledGate isAdmin={access.isAdmin}>
                  <Show
                    when={props.nav.customerId}
                    fallback={<CustomersTab onOpen={props.nav.openCustomer} />}
                    keyed
                  >
                    {(companyId) => (
                      // An invoice opened from the customer's Invoices
                      // sub-tab stays under the customer and returns to it.
                      <Show
                        when={props.nav.invoiceId}
                        fallback={
                          <MobileCustomerView
                            companyId={companyId}
                            nav={props.nav}
                          />
                        }
                        keyed
                      >
                        {(invoiceId) => (
                          <MobileInvoiceView
                            invoiceId={invoiceId}
                            onClose={props.nav.closeInvoice}
                          />
                        )}
                      </Show>
                    )}
                  </Show>
                </EnabledGate>
              </Match>
              <Match when={props.nav.tab === 'invoices'}>
                <EnabledGate isAdmin={access.isAdmin}>
                  <Show
                    when={props.nav.invoiceId}
                    fallback={
                      <MobileInvoicesView onOpen={props.nav.openInvoice} />
                    }
                    keyed
                  >
                    {(invoiceId) => (
                      <MobileInvoiceView
                        invoiceId={invoiceId}
                        onClose={props.nav.closeInvoice}
                      />
                    )}
                  </Show>
                </EnabledGate>
              </Match>
              <Match when={props.nav.tab === 'products'}>
                <EnabledGate isAdmin={access.isAdmin}>
                  <ProductsTab />
                </EnabledGate>
              </Match>
              <Match when={props.nav.tab === 'settings'}>
                <MobileSettingsView />
              </Match>
            </Switch>
          )}
        </BillingGate>
      </div>
    </>
  );
}

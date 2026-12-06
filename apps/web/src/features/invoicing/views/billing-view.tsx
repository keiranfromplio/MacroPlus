import { useViewTabHotkeys, ViewSidebar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { SplitHeaderLeft } from '@components/app/split-layout/components/SplitHeader';
import {
  splitRootScope,
  useSplitPanel,
} from '@components/app/split-layout/layoutUtils';
import { createSignal, Match, Show, Switch } from 'solid-js';
import { tabLabel } from '../components/labels';
import { BillingTabs } from '../components/tab-bar';
import {
  type BillingNavigation,
  INVOICING_TABS,
  type InvoicingTab,
} from '../core/navigation';
import { CustomerView } from './customer-view';
import { CustomersView } from './customers-view';
import { ProductsView } from './products-view';
import { SettingsView } from './settings-view';
import { BillingGate } from './shared/billing-gate';

/**
 * Billing on a computer: Customers, Products and Settings, all editable
 * (settings only by team admins). Reads `InvoicingContext`.
 */
export function BillingView(props: { nav: BillingNavigation }) {
  const [tabs, setTabs] = createSignal<HTMLElement>();
  const panel = useSplitPanel();
  if (panel) {
    useViewTabHotkeys<InvoicingTab>({
      scopeId: splitRootScope(panel),
      enabled: panel.isPanelActive,
      tabs,
      ids: () => [...INVOICING_TABS],
      activeId: () => props.nav.tab,
      setActiveId: props.nav.openTab,
      label: tabLabel,
    });
  }
  return (
    <>
      <SplitHeaderLeft>
        <ViewSidebar.Title caret={false}>
          {t('invoicing.title')}
        </ViewSidebar.Title>
        <BillingTabs
          ref={setTabs}
          value={props.nav.tab}
          onChange={props.nav.openTab}
        />
      </SplitHeaderLeft>
      <div class="flex size-full min-h-0 flex-col gap-3 pt-3">
        <BillingGate>
          {(access) => (
            <Switch>
              <Match when={props.nav.tab === 'customers'}>
                <Show
                  when={props.nav.customerId}
                  fallback={<CustomersView onOpen={props.nav.openCustomer} />}
                  keyed
                >
                  {(companyId) => (
                    <CustomerView companyId={companyId} nav={props.nav} />
                  )}
                </Show>
              </Match>
              <Match when={props.nav.tab === 'products'}>
                <ProductsView />
              </Match>
              <Match when={props.nav.tab === 'settings'}>
                <SettingsView isAdmin={access.isAdmin} />
              </Match>
            </Switch>
          )}
        </BillingGate>
      </div>
    </>
  );
}

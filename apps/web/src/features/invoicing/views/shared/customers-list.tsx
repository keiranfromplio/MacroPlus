import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { For, type JSX, Match, Switch } from 'solid-js';
import { BillingEmpty, LoadMore } from '../../components/list-state';
import { CustomerRow } from '../../components/rows';
import { SearchField } from '../../components/search-field';
import type { CustomersPage } from '../../primitives/customers-page';
import { ReadBoundary } from './read-boundary';

/**
 * Companies with a billing profile, searchable. The desktop view passes the
 * "Set up billing" control as `action`; touch devices pass none.
 */
export function CustomersList(props: {
  page: CustomersPage;
  onOpen(companyId: string): void;
  action?: JSX.Element;
}) {
  usePending('invoicing.customers', () => props.page.list().t === 'loading');
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="flex items-center gap-2 px-3">
        <div class="min-w-0 flex-1">
          <SearchField
            label={t('invoicing.customersSearch')}
            value={props.page.search()}
            onChange={props.page.setSearch}
          />
        </div>
        {props.action}
      </div>
      <ReadBoundary view={props.page.list()} onRetry={props.page.refetch}>
        {(customers) => (
          <Switch>
            <Match
              when={customers().length === 0 && props.page.search() === ''}
            >
              <BillingEmpty
                title={t('invoicing.customersEmpty')}
                description={
                  props.action ? t('invoicing.customersEmptyDetail') : undefined
                }
              />
            </Match>
            <Match when={customers().length === 0}>
              <BillingEmpty title={t('invoicing.customersNoMatch')} />
            </Match>
            <Match when>
              <p class="px-3 text-xs text-ink-muted">
                {t('invoicing.customerCount', { count: customers().length })}
              </p>
              <div class="min-h-0 flex-1 overflow-y-auto">
                <For each={customers()}>
                  {(customer) => (
                    <CustomerRow
                      customer={customer}
                      onOpen={() => props.onOpen(customer.companyId)}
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

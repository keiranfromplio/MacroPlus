import { formatLocale, t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { fireAndForget } from '@core/util/fireAndForget';
import { EmptyStatePanel } from '@ui';
import { For, Match, Switch } from 'solid-js';
import {
  BillingEmpty,
  BillingError,
  BillingLoading,
  LoadMore,
} from '../../components/list-state';
import { failureMessage, fieldErrorMessage } from '../../components/messages';
import { PriceRow } from '../../components/rows';
import { SearchField } from '../../components/search-field';
import { formatMoneyInput } from '../../core/money';
import type { PricesPage } from '../../primitives/prices-page';

/**
 * Every product with its default price beside the customer's. Customer
 * prices are editable only when `editable` is set (desktop).
 */
export function PricesList(props: { page: PricesPage; editable?: boolean }) {
  usePending('invoicing.prices', () => props.page.view().t === 'loading');
  const ready = () => {
    const view = props.page.view();
    return view.t === 'ready' ? view : undefined;
  };
  return (
    <Switch>
      <Match when={props.page.view().t === 'loading'}>
        <BillingLoading />
      </Match>
      <Match when={props.page.view().t === 'error'}>
        <BillingError onRetry={props.page.refetch} />
      </Match>
      <Match when={props.page.view().t === 'no-currency'}>
        <EmptyStatePanel centered title={t('invoicing.pricesNoCurrency')} />
      </Match>
      <Match when={ready()}>
        {(view) => (
          <div class="flex min-h-0 flex-1 flex-col gap-3">
            <div class="px-3">
              <SearchField
                label={t('invoicing.productsSearch')}
                value={props.page.search()}
                onChange={props.page.setSearch}
              />
            </div>
            <Switch>
              <Match
                when={view().rows.length === 0 && props.page.search() === ''}
              >
                <BillingEmpty
                  title={t('invoicing.pricesEmpty')}
                  description={t('invoicing.pricesEmptyDetail')}
                />
              </Match>
              <Match when={view().rows.length === 0}>
                <BillingEmpty title={t('invoicing.productsNoMatch')} />
              </Match>
              <Match when>
                <p class="px-3 text-xs text-ink-muted">
                  {t('invoicing.pricesTaxNote')}
                </p>
                <div class="min-h-0 flex-1 overflow-y-auto">
                  <For each={view().rows}>
                    {(row) => (
                      <PriceRow
                        row={row}
                        currency={view().currency}
                        locale={formatLocale()}
                        initialText={
                          row.customerPriceMinor === null
                            ? ''
                            : formatMoneyInput(
                                row.customerPriceMinor,
                                view().currency,
                                formatLocale()
                              )
                        }
                        onSave={
                          props.editable
                            ? async (text) => {
                                const result = await props.page.savePrice(
                                  row.product.id,
                                  text,
                                  formatLocale()
                                );
                                if (result.isOk()) return undefined;
                                return result.error.t === 'field'
                                  ? fieldErrorMessage(result.error.error)
                                  : failureMessage(result.error.failure.kind);
                              }
                            : undefined
                        }
                        onClear={
                          props.editable
                            ? () =>
                                fireAndForget(
                                  props.page.clearPrice(row.product.id),
                                  'invoicing.price.clear'
                                )
                            : undefined
                        }
                      />
                    )}
                  </For>
                  <LoadMore more={props.page.more} />
                </div>
              </Match>
            </Switch>
          </div>
        )}
      </Match>
    </Switch>
  );
}

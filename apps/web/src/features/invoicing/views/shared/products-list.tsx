import { formatLocale, t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { ToggleSwitch } from '@ui';
import { For, type JSX, Match, Switch } from 'solid-js';
import { BillingEmpty, LoadMore } from '../../components/list-state';
import { ProductRow } from '../../components/rows';
import { SearchField } from '../../components/search-field';
import type { Product } from '../../core/types';
import type { ProductsPage } from '../../primitives/products-page';
import { ReadBoundary } from './read-boundary';

/**
 * Products, searchable, with archived ones behind a switch. Edit and archive
 * appear only when the view passes their handlers (desktop).
 */
export function ProductsList(props: {
  page: ProductsPage;
  action?: JSX.Element;
  onEdit?(product: Product): void;
  onToggleArchived?(product: Product): void;
}) {
  usePending('invoicing.products', () => props.page.list().t === 'loading');
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="flex items-center gap-3 px-3">
        <div class="min-w-0 flex-1">
          <SearchField
            label={t('invoicing.productsSearch')}
            value={props.page.search()}
            onChange={props.page.setSearch}
          />
        </div>
        <ToggleSwitch
          size="md"
          label={t('invoicing.showArchived')}
          checked={props.page.showArchived()}
          onChange={props.page.setShowArchived}
        />
        {props.action}
      </div>
      <ReadBoundary view={props.page.list()} onRetry={props.page.refetch}>
        {(products) => (
          <Switch>
            <Match
              when={
                products().length === 0 &&
                props.page.search() === '' &&
                !props.page.showArchived()
              }
            >
              <BillingEmpty
                title={t('invoicing.productsEmpty')}
                description={
                  props.action ? t('invoicing.productsEmptyDetail') : undefined
                }
              />
            </Match>
            <Match when={products().length === 0}>
              <BillingEmpty title={t('invoicing.productsNoMatch')} />
            </Match>
            <Match when>
              <p class="px-3 text-xs text-ink-muted">
                {t('invoicing.productCount', { count: products().length })}
              </p>
              <div class="min-h-0 flex-1 overflow-y-auto">
                <For each={products()}>
                  {(product) => (
                    <ProductRow
                      product={product}
                      currency={props.page.currency()}
                      locale={formatLocale()}
                      onEdit={
                        props.onEdit ? () => props.onEdit?.(product) : undefined
                      }
                      onToggleArchived={
                        props.onToggleArchived
                          ? () => props.onToggleArchived?.(product)
                          : undefined
                      }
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

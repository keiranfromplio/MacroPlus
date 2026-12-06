import { formatLocale, t } from '@app/lib/i18n';
import { ActionDialogShell, Button, Dialog } from '@ui';
import { For, Match, Switch } from 'solid-js';
import { kindLabel } from '../components/labels';
import {
  BillingError,
  BillingLoading,
  LoadMore,
} from '../components/list-state';
import { SearchField } from '../components/search-field';
import { formatMoney } from '../core/money';
import type { Product } from '../core/types';
import { createProductPicker } from '../primitives/product-picker';

/**
 * Choose a product from the whole catalogue: the search runs on the server,
 * so a product is found whether or not its page has been loaded.
 */
export function ProductPickerDialog(props: {
  currency: string;
  onPick(product: Product): void;
  onClose(): void;
}) {
  const picker = createProductPicker();
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      position="center"
      class="ph-no-capture w-120"
      visibleScrim
    >
      <ActionDialogShell>
        <ActionDialogShell.Body>
          <ActionDialogShell.Header>
            <ActionDialogShell.Title>
              {t('invoicing.pickProduct')}
            </ActionDialogShell.Title>
          </ActionDialogShell.Header>
          <SearchField
            label={t('invoicing.productsSearch')}
            value={picker.search()}
            onChange={picker.setSearch}
          />
          <div class="max-h-80 min-h-24 overflow-y-auto">
            <Switch>
              <Match when={picker.products().t === 'loading'}>
                <BillingLoading rows={4} />
              </Match>
              <Match when={picker.products().t === 'error'}>
                <BillingError onRetry={picker.refetch} />
              </Match>
              <Match when>
                {(() => {
                  const view = picker.products();
                  const products = () => (view.t === 'ready' ? view.data : []);
                  return (
                    <Switch>
                      <Match when={products().length === 0}>
                        <p class="px-3 py-2 text-sm text-ink-muted">
                          {t('invoicing.productsNoMatch')}
                        </p>
                      </Match>
                      <Match when>
                        <For each={products()}>
                          {(product) => (
                            <button
                              type="button"
                              class="flex w-full min-w-0 items-center gap-3 rounded-lg px-3 py-2 text-left hover:bg-hover"
                              onClick={() => props.onPick(product)}
                            >
                              <span class="min-w-0 flex-1">
                                <span class="block truncate text-sm text-ink">
                                  {product.name}
                                </span>
                                <span class="block truncate text-xs text-ink-muted">
                                  {[kindLabel(product.kind), product.sku]
                                    .filter((part) => part !== '')
                                    .join(' · ')}
                                </span>
                              </span>
                              <span class="shrink-0 text-sm text-ink tabular-nums">
                                {formatMoney(
                                  product.defaultPriceMinor,
                                  props.currency,
                                  formatLocale()
                                )}
                              </span>
                            </button>
                          )}
                        </For>
                        <LoadMore more={picker.more} />
                      </Match>
                    </Switch>
                  );
                })()}
              </Match>
            </Switch>
          </div>
        </ActionDialogShell.Body>
        <ActionDialogShell.Footer>
          <Button type="button" variant="ghost" onClick={props.onClose}>
            {t('invoicing.cancel')}
          </Button>
        </ActionDialogShell.Footer>
      </ActionDialogShell>
    </Dialog>
  );
}

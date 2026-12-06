import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { createSignal, Match, Show, Switch } from 'solid-js';
import { failureMessage } from '../components/messages';
import {
  createProductsPage,
  type ProductEditing,
} from '../primitives/products-page';
import { ProductDialog } from './product-dialog';
import { ProductsList } from './shared/products-list';

/** The Products tab on a computer: the list, create, edit and archive. */
export function ProductsView() {
  const page = createProductsPage();
  const [archiveError, setArchiveError] = createSignal<string>();
  const currency = () => page.currency();
  const newProductCurrency = () =>
    page.editing().t === 'new' ? currency() : undefined;

  return (
    <>
      <Show when={currency() === null}>
        <p class="px-3 text-sm text-ink-muted">
          {t('invoicing.productsNoCurrency')}
        </p>
      </Show>
      <Show when={archiveError()}>
        {(message) => (
          <p role="alert" class="px-3 text-sm text-failure">
            {message()}
          </p>
        )}
      </Show>
      <ProductsList
        page={page}
        action={
          <Button
            variant="primary"
            disabled={!currency()}
            onClick={page.startNew}
          >
            {t('invoicing.newProduct')}
          </Button>
        }
        onEdit={page.startEdit}
        onToggleArchived={async (product) => {
          const failure = await page.setArchived(product, !product.archived);
          setArchiveError(failure ? failureMessage(failure.kind) : undefined);
        }}
      />
      <Switch>
        <Match when={newProductCurrency()}>
          {(code) => (
            <ProductDialog
              product={undefined}
              currency={code()}
              defaultTaxRateId={page.defaultTaxRateId()}
              taxRates={page.taxRates()}
              onClose={page.closeEditor}
            />
          )}
        </Match>
        <Match when={editingProduct(page.editing())}>
          {(product) => (
            <Show when={currency()}>
              {(code) => (
                <ProductDialog
                  product={product()}
                  currency={code()}
                  defaultTaxRateId={page.defaultTaxRateId()}
                  taxRates={page.taxRates()}
                  onClose={page.closeEditor}
                />
              )}
            </Show>
          )}
        </Match>
      </Switch>
    </>
  );
}

function editingProduct(editing: ProductEditing) {
  return editing.t === 'edit' ? editing.product : undefined;
}

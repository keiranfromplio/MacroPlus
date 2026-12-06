import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingFailure, InvoicingMore } from '../context/sources';
import {
  emptyProductDraft,
  type ProductDraft,
  type ProductField,
  productToDraft,
  validateProductDraft,
} from '../core/drafts';
import { filterArchivedProducts } from '../core/search';
import type { Product } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';
import { createProductSearch } from './product-search';
import { type ReadView, readView } from './read-state';

export type ProductEditing =
  | { t: 'closed' }
  | { t: 'new' }
  | { t: 'edit'; product: Product };

export type ProductsPage = {
  list: Accessor<ReadView<Product[]>>;
  search: Accessor<string>;
  setSearch(search: string): void;
  showArchived: Accessor<boolean>;
  setShowArchived(show: boolean): void;
  /** The currency prices are entered in; null until settings name one. */
  currency: Accessor<string | null | undefined>;
  taxRates: Accessor<{ id: string; name: string; rateBps: number }[]>;
  defaultTaxRateId: Accessor<string | null>;
  editing: Accessor<ProductEditing>;
  startNew(): void;
  startEdit(product: Product): void;
  closeEditor(): void;
  setArchived(
    product: Product,
    archived: boolean
  ): Promise<InvoicingFailure | undefined>;
  /** The next page of the list, under the current search. */
  more: InvoicingMore;
  refetch(): void;
};

/**
 * The Products tab: the list with its filters, and which product is open. The
 * search runs on the server over the whole catalogue; only the archived
 * switch filters what has loaded.
 */
export function createProductsPage(): ProductsPage {
  const context = useInvoicingContext();
  const search = createProductSearch();
  const products = context.createProducts(search.term);
  const settings = context.createSettings();
  const taxRates = context.createTaxRates();
  const [showArchived, setShowArchived] = createSignal(false);
  const [editing, setEditing] = createSignal<ProductEditing>({ t: 'closed' });

  const all = createMemo(() => readView(products.products));
  const list = createMemo<ReadView<Product[]>>(() => {
    const view = all();
    if (view.t !== 'ready') return view;
    return {
      t: 'ready',
      data: filterArchivedProducts(view.data, showArchived()),
    };
  });

  return {
    list,
    search: search.text,
    setSearch: search.setText,
    showArchived,
    setShowArchived,
    currency: () => settings.settings.data()?.currency,
    taxRates: () => taxRates.rates.data() ?? [],
    defaultTaxRateId: () => settings.settings.data()?.defaultTaxRateId ?? null,
    editing,
    startNew: () => setEditing({ t: 'new' }),
    startEdit: (product) => setEditing({ t: 'edit', product }),
    closeEditor: () => setEditing({ t: 'closed' }),
    setArchived: async (product, archived) => {
      const result = await products.setArchived.run({
        id: product.id,
        archived,
      });
      return result.isErr() ? result.error : undefined;
    },
    more: products.products.more,
    refetch: () => {
      fireAndForget(products.products.refetch(), 'invoicing.refetch');
    },
  };
}

/** The product dialog's form; a product being edited starts from its values. */
export function createProductEditor(options: {
  product: Product | undefined;
  currency: string;
  locale: string;
  defaultTaxRateId: string | null;
  onSaved(): void;
}): DraftForm<ProductDraft, ProductField> {
  const products = useInvoicingContext().createProducts();
  const { product, currency, locale } = options;
  return createDraftForm({
    initial: product
      ? productToDraft(product, currency, locale)
      : emptyProductDraft(options.defaultTaxRateId),
    validate: (draft) => validateProductDraft(draft, currency, locale),
    save: (input) =>
      product
        ? products.update.run({ id: product.id, input })
        : products.create.run(input),
    trace: product ? 'invoicing.product.update' : 'invoicing.product.create',
    attributes: { kind: product?.kind ?? 'new' },
    onSaved: options.onSaved,
  });
}

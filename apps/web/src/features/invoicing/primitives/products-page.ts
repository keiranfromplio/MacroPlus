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
import { filterProducts } from '../core/search';
import type { Product } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';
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
  /** The next page of the list; search and filters cover loaded pages. */
  more: InvoicingMore;
  refetch(): void;
};

/** The Products tab: the list with its filters, and which product is open. */
export function createProductsPage(): ProductsPage {
  const context = useInvoicingContext();
  const products = context.createProducts();
  const settings = context.createSettings();
  const taxRates = context.createTaxRates();
  const [search, setSearch] = createSignal('');
  const [showArchived, setShowArchived] = createSignal(false);
  const [editing, setEditing] = createSignal<ProductEditing>({ t: 'closed' });

  const all = createMemo(() => readView(products.products));
  const list = createMemo<ReadView<Product[]>>(() => {
    const view = all();
    if (view.t !== 'ready') return view;
    return {
      t: 'ready',
      data: filterProducts(view.data, search(), showArchived()),
    };
  });

  return {
    list,
    search,
    setSearch,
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

import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingMore } from '../context/sources';
import { filterArchivedProducts } from '../core/search';
import type { Product } from '../core/types';
import { createProductSearch } from './product-search';
import { type ReadView, readView } from './read-state';

export type ProductPicker = {
  search: Accessor<string>;
  setSearch(search: string): void;
  /** Active products matching the search, from the whole catalogue. */
  products: Accessor<ReadView<Product[]>>;
  more: InvoicingMore;
  refetch(): void;
};

/**
 * What a product picker lists: the catalogue searched on the server, so a
 * product is found whether or not its page has loaded. Archived products are
 * not offered for new lines.
 */
export function createProductPicker(): ProductPicker {
  const search = createProductSearch();
  const source = useInvoicingContext().createProducts(search.term);
  const all = createMemo(() => readView(source.products));
  return {
    search: search.text,
    setSearch: search.setText,
    products: createMemo<ReadView<Product[]>>(() => {
      const view = all();
      if (view.t !== 'ready') return view;
      return { t: 'ready', data: filterArchivedProducts(view.data, false) };
    }),
    more: source.products.more,
    refetch: () => {
      fireAndForget(source.products.refetch(), 'invoicing.refetch');
    },
  };
}

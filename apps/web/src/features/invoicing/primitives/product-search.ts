import { debouncedDependent } from '@core/util/debounce';
import { type Accessor, createSignal } from 'solid-js';

/** How long typing pauses before the catalogue is searched. */
export const PRODUCT_SEARCH_DEBOUNCE_MS = 300;

export type ProductSearch = {
  /** What the field shows. */
  text: Accessor<string>;
  setText(text: string): void;
  /** What the server is asked: the text once typing has paused. */
  term: Accessor<string>;
};

/** A search field's text and the debounced term the catalogue is read with. */
export function createProductSearch(): ProductSearch {
  const [text, setText] = createSignal('');
  const term = debouncedDependent(text, PRODUCT_SEARCH_DEBOUNCE_MS);
  return { text, setText, term };
}

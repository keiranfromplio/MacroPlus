import { fireAndForget } from '@core/util/fireAndForget';
import { err, ok, type Result } from 'neverthrow';
import { type Accessor, createMemo } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingFailure } from '../context/sources';
import { parseMoneyInput } from '../core/money';
import { type CustomerPriceRow, customerPriceRows } from '../core/price';
import { decimalFieldError, type FieldError } from '../core/validation';

export type PricesView =
  | { t: 'loading' }
  | { t: 'error' }
  | { t: 'no-currency' }
  | { t: 'ready'; currency: string; rows: CustomerPriceRow[] };

export type PriceSaveError =
  | { t: 'field'; error: FieldError }
  | { t: 'failed'; failure: InvoicingFailure };

export type PricesPage = {
  view: Accessor<PricesView>;
  /** Saves what was typed as the customer's price; an empty entry clears it. */
  savePrice(
    productId: string,
    text: string,
    locale: string
  ): Promise<Result<void, PriceSaveError>>;
  clearPrice(productId: string): Promise<InvoicingFailure | undefined>;
  refetch(): void;
};

/** A customer's Prices tab: every product with the default beside the price. */
export function createPricesPage(companyId: Accessor<string>): PricesPage {
  const context = useInvoicingContext();
  const products = context.createProducts();
  const prices = context.createCustomerPrices(companyId);
  const settings = context.createSettings();

  const view = createMemo<PricesView>(() => {
    const productList = products.products.data();
    const priceList = prices.prices.data();
    const currency = settings.settings.data()?.currency;
    if (productList && priceList && currency !== undefined) {
      if (currency === null) return { t: 'no-currency' };
      return {
        t: 'ready',
        currency,
        rows: customerPriceRows(productList, priceList),
      };
    }
    const failed =
      products.products.isError() ||
      prices.prices.isError() ||
      settings.settings.isError();
    return failed ? { t: 'error' } : { t: 'loading' };
  });

  const clearPrice: PricesPage['clearPrice'] = async (productId) => {
    const result = await prices.clear.run(productId);
    return result.isErr() ? result.error : undefined;
  };

  return {
    view,
    savePrice: async (productId, text, locale) => {
      const current = view();
      if (current.t !== 'ready') return err({ t: 'field', error: 'required' });
      if (text.trim() === '') {
        const failure = await clearPrice(productId);
        return failure ? err({ t: 'failed', failure }) : ok(undefined);
      }
      const parsed = parseMoneyInput(text, current.currency, locale);
      if (parsed.isErr()) {
        return err({ t: 'field', error: decimalFieldError(parsed.error) });
      }
      const result = await prices.set.run({
        productId,
        priceMinor: parsed.value,
      });
      return result.isErr()
        ? err({ t: 'failed', failure: result.error })
        : ok(undefined);
    },
    clearPrice,
    refetch: () => {
      fireAndForget(products.products.refetch(), 'invoicing.refetch');
      fireAndForget(prices.prices.refetch(), 'invoicing.refetch');
      fireAndForget(settings.settings.refetch(), 'invoicing.refetch');
    },
  };
}

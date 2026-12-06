import type { CustomerPrice, Product } from './types';

/** Where a unit price came from, nearest to the invoice line first. */
export type PriceSource =
  | 'line'
  | 'recurring-service'
  | 'customer'
  | 'product-default';

export type PriceCandidates = {
  /** The price typed on the invoice line. */
  linePriceMinor?: number | null;
  /** The price set on the customer's recurring service. */
  recurringServicePriceMinor?: number | null;
  /** The customer's own price for the product. */
  customerPriceMinor?: number | null;
  productDefaultPriceMinor: number;
};

/**
 * The unit price of a line is the first of these that exists: the price typed
 * on the line, the customer's recurring service price, the customer's own
 * price for the product, then the product's default. Zero is a real price
 * (free), so only a missing value falls through.
 */
export function resolveUnitPrice(candidates: PriceCandidates): {
  priceMinor: number;
  source: PriceSource;
} {
  if (candidates.linePriceMinor != null) {
    return { priceMinor: candidates.linePriceMinor, source: 'line' };
  }
  if (candidates.recurringServicePriceMinor != null) {
    return {
      priceMinor: candidates.recurringServicePriceMinor,
      source: 'recurring-service',
    };
  }
  if (candidates.customerPriceMinor != null) {
    return { priceMinor: candidates.customerPriceMinor, source: 'customer' };
  }
  return {
    priceMinor: candidates.productDefaultPriceMinor,
    source: 'product-default',
  };
}

/** One product on a customer's Prices tab: the default beside the customer's own. */
export type CustomerPriceRow = {
  product: Product;
  defaultPriceMinor: number;
  customerPriceMinor: number | null;
  /** What a new line for this customer would charge. */
  effectivePriceMinor: number;
  source: Extract<PriceSource, 'customer' | 'product-default'>;
};

/**
 * Active products with the customer's price beside the default. An archived
 * product stays listed only while the customer still has a price for it, so
 * the price can be seen and removed.
 */
export function customerPriceRows(
  products: readonly Product[],
  prices: readonly CustomerPrice[]
): CustomerPriceRow[] {
  const byProduct = new Map(prices.map((price) => [price.productId, price]));
  return products
    .filter((product) => !product.archived || byProduct.has(product.id))
    .map((product) => {
      const customerPriceMinor = byProduct.get(product.id)?.priceMinor ?? null;
      const resolved = resolveUnitPrice({
        customerPriceMinor,
        productDefaultPriceMinor: product.defaultPriceMinor,
      });
      return {
        product,
        defaultPriceMinor: product.defaultPriceMinor,
        customerPriceMinor,
        effectivePriceMinor: resolved.priceMinor,
        source: resolved.source === 'customer' ? 'customer' : 'product-default',
      };
    });
}

/** The customer's own price for `productId`, or null when it has none. */
export function customerPriceOf(
  prices: readonly CustomerPrice[],
  productId: string
): number | null {
  return (
    prices.find((price) => price.productId === productId)?.priceMinor ?? null
  );
}

/**
 * What a recurring service charges per unit and where that comes from: its
 * own price when set, else the customer's price for the product, else the
 * product's default. A line a person has typed a price on overrides all of
 * these, and is the line's, not the service's.
 */
export function serviceUnitPrice(
  service: { priceOverrideMinor: number | null; product: Product },
  customerPrices: readonly CustomerPrice[]
): { priceMinor: number; source: PriceSource } {
  return resolveUnitPrice({
    recurringServicePriceMinor: service.priceOverrideMinor,
    customerPriceMinor: customerPriceOf(customerPrices, service.product.id),
    productDefaultPriceMinor: service.product.defaultPriceMinor,
  });
}

/**
 * The price a new invoice line for `product` starts at: the customer's price
 * for it, else the product's default. A person's typed price then replaces it.
 */
export function newLinePrice(
  product: Product,
  customerPrices: readonly CustomerPrice[]
): { priceMinor: number; source: PriceSource } {
  return resolveUnitPrice({
    customerPriceMinor: customerPriceOf(customerPrices, product.id),
    productDefaultPriceMinor: product.defaultPriceMinor,
  });
}

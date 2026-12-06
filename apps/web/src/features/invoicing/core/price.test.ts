// @vitest-environment node
import { describe, expect, it } from 'vitest';
import {
  customerPriceOf,
  customerPriceRows,
  newLinePrice,
  resolveUnitPrice,
  serviceUnitPrice,
} from './price';
import type { CustomerPrice, Product } from './types';

describe('resolveUnitPrice', () => {
  it('takes the nearest price that exists', () => {
    const all = {
      linePriceMinor: 100,
      recurringServicePriceMinor: 200,
      customerPriceMinor: 300,
      productDefaultPriceMinor: 400,
    };
    expect(resolveUnitPrice(all)).toEqual({ priceMinor: 100, source: 'line' });
    expect(resolveUnitPrice({ ...all, linePriceMinor: null })).toEqual({
      priceMinor: 200,
      source: 'recurring-service',
    });
    expect(
      resolveUnitPrice({
        ...all,
        linePriceMinor: null,
        recurringServicePriceMinor: undefined,
      })
    ).toEqual({ priceMinor: 300, source: 'customer' });
    expect(
      resolveUnitPrice({
        productDefaultPriceMinor: 400,
        customerPriceMinor: null,
      })
    ).toEqual({ priceMinor: 400, source: 'product-default' });
  });

  it('treats a price of zero as a real price', () => {
    expect(
      resolveUnitPrice({ customerPriceMinor: 0, productDefaultPriceMinor: 400 })
    ).toEqual({ priceMinor: 0, source: 'customer' });
  });
});

const product = (
  id: string,
  defaultPriceMinor: number,
  archived = false
): Product => ({
  id,
  kind: 'service',
  sku: id,
  name: id,
  unit: 'each',
  defaultPriceMinor,
  costMinor: null,
  taxRateId: null,
  defaultInterval: 'none',
  billInAdvance: false,
  stockTracked: false,
  serialised: false,
  archived,
});

describe('customerPriceRows', () => {
  const prices: CustomerPrice[] = [
    { companyId: 'c', productId: 'a', priceMinor: 900 },
    { companyId: 'c', productId: 'old', priceMinor: 50 },
  ];

  it('shows the default beside the customer price', () => {
    const rows = customerPriceRows(
      [product('a', 1000), product('b', 2000)],
      prices
    );
    expect(
      rows.map((row) => [
        row.product.id,
        row.defaultPriceMinor,
        row.customerPriceMinor,
        row.effectivePriceMinor,
        row.source,
      ])
    ).toEqual([
      ['a', 1000, 900, 900, 'customer'],
      ['b', 2000, null, 2000, 'product-default'],
    ]);
  });

  it('keeps an archived product only while the customer has a price for it', () => {
    const rows = customerPriceRows(
      [
        product('a', 1000, true),
        product('old', 70, true),
        product('gone', 5, true),
      ],
      prices
    );
    expect(rows.map((row) => row.product.id)).toEqual(['a', 'old']);
  });
});

describe('serviceUnitPrice and newLinePrice', () => {
  const product = {
    id: 'p1',
    kind: 'service',
    sku: '',
    name: 'Hosting',
    unit: 'month',
    defaultPriceMinor: 4900,
    costMinor: null,
    taxRateId: null,
    defaultInterval: 'monthly',
    billInAdvance: false,
    stockTracked: false,
    serialised: false,
    archived: false,
  } satisfies Product;
  const prices: CustomerPrice[] = [
    { companyId: 'c1', productId: 'p1', priceMinor: 4500 },
  ];

  it('prefers the service price, then the customer price, then the default', () => {
    expect(
      serviceUnitPrice({ priceOverrideMinor: 4000, product }, prices)
    ).toEqual({ priceMinor: 4000, source: 'recurring-service' });
    expect(
      serviceUnitPrice({ priceOverrideMinor: null, product }, prices)
    ).toEqual({ priceMinor: 4500, source: 'customer' });
    expect(serviceUnitPrice({ priceOverrideMinor: null, product }, [])).toEqual(
      { priceMinor: 4900, source: 'product-default' }
    );
  });

  it('starts a new line at the customer price, else the default', () => {
    expect(newLinePrice(product, prices)).toEqual({
      priceMinor: 4500,
      source: 'customer',
    });
    expect(newLinePrice(product, [])).toEqual({
      priceMinor: 4900,
      source: 'product-default',
    });
    expect(customerPriceOf(prices, 'other')).toBeNull();
  });
});

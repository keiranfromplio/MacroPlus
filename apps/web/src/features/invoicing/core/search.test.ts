// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { companiesWithoutBilling, filterArchivedProducts } from './search';
import type { Customer, Product } from './types';

const customer = (
  companyId: string,
  companyName: string,
  extra: Partial<Customer> = {}
): Customer => ({
  companyId,
  companyName,
  billingEmailsTo: [],
  billingEmailsCc: [],
  address: '',
  taxNumber: '',
  dueDayOverride: null,
  invoicePerSite: false,
  status: 'active',
  ...extra,
});

describe('filterArchivedProducts', () => {
  const product = (id: string, name: string, archived: boolean): Product => ({
    id,
    kind: 'physical',
    sku: `SKU-${id}`,
    name,
    unit: 'each',
    defaultPriceMinor: 100,
    costMinor: null,
    taxRateId: null,
    defaultInterval: 'none',
    billInAdvance: false,
    stockTracked: false,
    serialised: false,
    archived,
  });
  const products = [
    product('a', 'Router', false),
    product('b', 'Switch', true),
  ];

  it('hides archived products unless asked', () => {
    expect(filterArchivedProducts(products, false).map((p) => p.id)).toEqual([
      'a',
    ]);
    expect(filterArchivedProducts(products, true).map((p) => p.id)).toEqual([
      'a',
      'b',
    ]);
  });
});

describe('companiesWithoutBilling', () => {
  it('leaves out companies that already have a profile', () => {
    expect(
      companiesWithoutBilling(
        [
          { id: '1', name: 'A' },
          { id: '2', name: 'B' },
        ],
        [customer('1', 'A')]
      )
    ).toEqual([{ id: '2', name: 'B' }]);
  });
});

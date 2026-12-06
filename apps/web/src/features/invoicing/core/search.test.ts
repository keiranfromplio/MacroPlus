// @vitest-environment node
import { describe, expect, it } from 'vitest';
import {
  companiesWithoutBilling,
  filterCustomers,
  filterProducts,
} from './search';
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

describe('filterCustomers', () => {
  const customers = [
    customer('1', 'Northwind Traders', {
      billingEmailsTo: ['ap@northwind.example'],
    }),
    customer('2', 'Southwind Ltd', { taxNumber: 'GB123' }),
  ];

  it('needs every term, in any order, across name, tax number and emails', () => {
    expect(filterCustomers(customers, 'wind').map((c) => c.companyId)).toEqual([
      '1',
      '2',
    ]);
    expect(
      filterCustomers(customers, 'traders north').map((c) => c.companyId)
    ).toEqual(['1']);
    expect(
      filterCustomers(customers, 'ap@north').map((c) => c.companyId)
    ).toEqual(['1']);
    expect(
      filterCustomers(customers, 'gb123 wind').map((c) => c.companyId)
    ).toEqual(['2']);
    expect(filterCustomers(customers, '  ')).toHaveLength(2);
  });
});

describe('filterProducts', () => {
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

  it('hides archived products unless asked and matches the SKU', () => {
    expect(filterProducts(products, '', false).map((p) => p.id)).toEqual(['a']);
    expect(filterProducts(products, '', true).map((p) => p.id)).toEqual([
      'a',
      'b',
    ]);
    expect(filterProducts(products, 'sku-b', true).map((p) => p.id)).toEqual([
      'b',
    ]);
    expect(filterProducts(products, 'sku-b', false)).toEqual([]);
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

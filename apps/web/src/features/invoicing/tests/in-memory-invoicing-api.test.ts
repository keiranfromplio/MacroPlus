// @vitest-environment node
import { describe, expect, it } from 'vitest';
import type { ProductInput } from '../core/types';
import { createInMemoryInvoicingApi } from './in-memory-invoicing-api';

const productInput = (sku: string): ProductInput => ({
  kind: 'physical',
  sku,
  name: 'Widget',
  unit: 'each',
  defaultPriceMinor: 500,
  costMinor: null,
  taxRateId: null,
  defaultInterval: 'none',
  billInAdvance: false,
  stockTracked: false,
  serialised: false,
});

describe('in-memory invoicing api', () => {
  it('refuses a duplicate SKU and a tax rate that is in use', async () => {
    const { api } = createInMemoryInvoicingApi();
    const rate = (
      await api.createTaxRate({ name: 'Standard', rateBps: 2000 })
    )._unsafeUnwrap();
    expect((await api.createProduct(productInput('A-1'))).isOk()).toBe(true);
    const duplicate = await api.createProduct(productInput('A-1'));
    expect(duplicate._unsafeUnwrapErr()[0]?.code).toBe('CONFLICT');

    await api.saveSettings({
      ...(await api.getSettings())._unsafeUnwrap(),
      currency: 'USD',
      timeZone: 'UTC',
      defaultTaxRateId: rate.id,
    });
    const removed = await api.deleteTaxRate(rate.id);
    expect(removed._unsafeUnwrapErr()[0]?.code).toBe('CONFLICT');
  });

  it('keeps settings writes to admins', async () => {
    const { api, setAccess } = createInMemoryInvoicingApi();
    setAccess({ allowed: true, isAdmin: false });
    const settings = (await api.getSettings())._unsafeUnwrap();
    const saved = await api.saveSettings({
      ...settings,
      currency: 'USD',
      timeZone: 'UTC',
    });
    expect(saved._unsafeUnwrapErr()[0]?.code).toBe('FORBIDDEN');
  });

  it('pages lists the way the service does', async () => {
    const { api } = createInMemoryInvoicingApi({ pageSize: 1 });
    await api.createProduct(productInput('A-1'));
    await api.createProduct(productInput('A-2'));
    const first = (await api.listProducts())._unsafeUnwrap();
    expect(first.items.map((product) => product.sku)).toEqual(['A-1']);
    expect(first.nextCursor).not.toBeNull();
    const second = (
      await api.listProducts({ after: first.nextCursor ?? undefined })
    )._unsafeUnwrap();
    expect(second.items.map((product) => product.sku)).toEqual(['A-2']);
    expect(second.nextCursor).toBeNull();
  });
});

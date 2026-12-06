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

  it('searches the whole catalogue by name or SKU and keeps paging under the search', async () => {
    const { api } = createInMemoryInvoicingApi({ pageSize: 2 });
    for (const [index, name] of [
      'Cable',
      'Router A',
      'Switch',
      'Router B',
      'Router C',
    ].entries()) {
      await api.createProduct({
        ...productInput(`SKU-${index}`),
        name,
      });
    }

    const first = (
      await api.listProducts({ search: 'router' })
    )._unsafeUnwrap();
    expect(first.items.map((product) => product.name)).toEqual([
      'Router A',
      'Router B',
    ]);
    const second = (
      await api.listProducts({
        search: 'router',
        after: first.nextCursor ?? undefined,
      })
    )._unsafeUnwrap();
    expect(second.items.map((product) => product.name)).toEqual(['Router C']);
    expect(second.nextCursor).toBeNull();

    const bySku = (await api.listProducts({ search: 'sku-2' }))._unsafeUnwrap();
    expect(bySku.items.map((product) => product.name)).toEqual(['Switch']);
  });

  it('turns Billing on only once a currency and a time zone are saved', async () => {
    const { api } = createInMemoryInvoicingApi({
      settings: { enabled: false, currency: null, timeZone: null },
    });
    const refused = await api.setInvoicingEnabled(true);
    expect(refused._unsafeUnwrapErr()[0]?.code).toBe('INVALID');

    const saved = (await api.getSettings())._unsafeUnwrap();
    await api.saveSettings({ ...saved, currency: 'USD', timeZone: 'UTC' });
    const enabled = (await api.setInvoicingEnabled(true))._unsafeUnwrap();
    expect(enabled.enabled).toBe(true);
    // A later save leaves the switch where it is.
    const resaved = await api.saveSettings({
      ...enabled,
      currency: 'EUR',
      timeZone: 'UTC',
    });
    expect(resaved._unsafeUnwrap().enabled).toBe(true);
  });
});

describe('in-memory invoices', () => {
  const header = {
    siteId: null,
    issueDate: '2027-03-01',
    dueDate: '2027-03-20',
  };
  const text = { kind: 'text' as const, description: 'Note' };

  it('refuses an edit made against a stale version and changes nothing', async () => {
    const { api } = createInMemoryInvoicingApi();
    const customer = (
      await api.createCustomer('company-1', {
        billingEmailsTo: [],
        billingEmailsCc: [],
        address: '',
        taxNumber: '',
        dueDayOverride: null,
        invoicePerSite: false,
        status: 'active',
      })
    )._unsafeUnwrap();
    const draft = (
      await api.createInvoice({ companyId: customer.companyId, ...header })
    )._unsafeUnwrap();
    const added = (
      await api.addInvoiceLine(draft.id, draft.version, text)
    )._unsafeUnwrap();
    expect(added.version).toBeGreaterThan(draft.version);

    const stale = await api.addInvoiceLine(draft.id, draft.version, text);
    expect(stale._unsafeUnwrapErr()[0]?.code).toBe('CONFLICT');
    const after = (await api.getInvoice(draft.id))._unsafeUnwrap();
    expect(after.lines).toHaveLength(1);
  });

  it('pages invoices newest issue date first by keyset', async () => {
    const { api } = createInMemoryInvoicingApi({ pageSize: 2 });
    const none = {
      status: null,
      issuedFrom: null,
      issuedTo: null,
      companyId: null,
    };
    const dates = ['2027-01-01', '2027-02-01', '2027-03-01'];
    for (const issueDate of dates) {
      await api.createInvoice({ companyId: 'company-1', ...header, issueDate });
    }
    const first = (await api.listInvoices({ filter: none }))._unsafeUnwrap();
    expect(first.items.map((invoice) => invoice.issueDate)).toEqual([
      '2027-03-01',
      '2027-02-01',
    ]);
    expect(first.nextCursor).toBeTruthy();
    const second = (
      await api.listInvoices({
        filter: none,
        after: first.nextCursor ?? undefined,
      })
    )._unsafeUnwrap();
    expect(second.items.map((invoice) => invoice.issueDate)).toEqual([
      '2027-01-01',
    ]);
  });

  it('deletes a draft at its current version only', async () => {
    const { api } = createInMemoryInvoicingApi();
    const draft = (
      await api.createInvoice({ companyId: 'company-1', ...header })
    )._unsafeUnwrap();
    expect(
      (
        await api.deleteInvoice(draft.id, draft.version + 1)
      )._unsafeUnwrapErr()[0]?.code
    ).toBe('CONFLICT');
    expect((await api.deleteInvoice(draft.id, draft.version)).isOk()).toBe(
      true
    );
    expect((await api.getInvoice(draft.id)).isErr()).toBe(true);
  });
});

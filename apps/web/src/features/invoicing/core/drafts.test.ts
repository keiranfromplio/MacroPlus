// @vitest-environment node
import { describe, expect, it } from 'vitest';
import {
  customerToDraft,
  emptyCustomerDraft,
  emptyProductDraft,
  settingsToDraft,
  validateCustomerDraft,
  validateProductDraft,
  validateSettingsDraft,
} from './drafts';
import { parseEmailList } from './validation';

describe('validateProductDraft', () => {
  const draft = {
    ...emptyProductDraft(null),
    name: 'Hosting',
    unit: 'month',
    defaultPrice: '49.00',
  };

  it('saves switches a kind makes meaningless as off', () => {
    const physical = validateProductDraft(
      {
        ...draft,
        kind: 'physical',
        defaultInterval: 'monthly',
        billInAdvance: true,
        stockTracked: true,
        serialised: true,
      },
      'USD',
      'en-US'
    )._unsafeUnwrap();
    expect(physical).toMatchObject({
      defaultInterval: 'none',
      billInAdvance: false,
      stockTracked: true,
      serialised: true,
    });

    const service = validateProductDraft(
      {
        ...draft,
        defaultInterval: 'annual',
        billInAdvance: true,
        stockTracked: true,
        serialised: true,
      },
      'USD',
      'en-US'
    )._unsafeUnwrap();
    expect(service).toMatchObject({
      defaultInterval: 'annual',
      billInAdvance: true,
      stockTracked: false,
      serialised: false,
    });
  });

  it('serial numbers need stock tracking and advance billing needs an interval', () => {
    const untracked = validateProductDraft(
      { ...draft, kind: 'physical', serialised: true, billInAdvance: true },
      'USD',
      'en-US'
    )._unsafeUnwrap();
    expect(untracked.serialised).toBe(false);
    expect(untracked.billInAdvance).toBe(false);
  });

  it('names every wrong field at once', () => {
    expect(
      validateProductDraft(
        { ...draft, name: ' ', defaultPrice: 'x', cost: '1.234' },
        'USD',
        'en-US'
      )._unsafeUnwrapErr()
    ).toEqual({
      name: 'required',
      defaultPrice: 'invalid',
      cost: 'too-many-decimals',
    });
  });

  it('keeps an empty cost as no cost', () => {
    expect(
      validateProductDraft(draft, 'USD', 'en-US')._unsafeUnwrap().costMinor
    ).toBeNull();
  });
});

describe('validateCustomerDraft', () => {
  it('reads address lists and the optional due-day override', () => {
    const input = validateCustomerDraft({
      ...emptyCustomerDraft(),
      billingEmailsTo: 'a@example.com; B@example.com, a@EXAMPLE.com',
      billingEmailsCc: '',
      dueDayOverride: '5',
    })._unsafeUnwrap();
    expect(input.billingEmailsTo).toEqual(['a@example.com', 'B@example.com']);
    expect(input.dueDayOverride).toBe(5);
    expect(
      validateCustomerDraft(emptyCustomerDraft())._unsafeUnwrap().dueDayOverride
    ).toBeNull();
  });

  it('rejects a typo instead of dropping the recipient', () => {
    expect(
      validateCustomerDraft({
        ...emptyCustomerDraft(),
        billingEmailsTo: 'a@example.com, nope',
        dueDayOverride: '31',
      })._unsafeUnwrapErr()
    ).toEqual({
      billingEmailsTo: 'invalid-email',
      dueDayOverride: 'invalid-day',
    });
  });

  it('round-trips a saved customer', () => {
    const customer = {
      companyId: 'c',
      companyName: 'Acme',
      billingEmailsTo: ['a@example.com'],
      billingEmailsCc: ['b@example.com'],
      address: '1 Main St',
      taxNumber: 'T1',
      dueDayOverride: 10,
      invoicePerSite: true,
      status: 'inactive' as const,
    };
    const { companyId, companyName, ...input } = customer;
    expect(
      validateCustomerDraft(customerToDraft(customer))._unsafeUnwrap()
    ).toEqual(input);
  });
});

describe('validateSettingsDraft', () => {
  const valid = {
    currency: 'usd',
    timeZone: 'Europe/London',
    defaultTaxRateId: null,
    numberPrefix: ' INV- ',
    dueDayOfMonth: '20',
    senderName: 'Accounts',
    senderEmail: 'billing@example.com',
    replyToEmail: '',
    introText: '',
    footerText: '',
    paymentDetails: '',
  };

  it('normalises the currency and trims text', () => {
    expect(validateSettingsDraft(valid)._unsafeUnwrap()).toMatchObject({
      currency: 'USD',
      numberPrefix: 'INV-',
      dueDayOfMonth: 20,
      replyToEmail: '',
    });
  });

  it('needs a currency and a time zone, which a new team has not chosen', () => {
    const unset = settingsToDraft({
      ...valid,
      enabled: false,
      currency: null,
      timeZone: null,
      dueDayOfMonth: 20,
    });
    expect(validateSettingsDraft(unset)._unsafeUnwrapErr()).toEqual({
      currency: 'required',
      timeZone: 'required',
    });
  });

  it('refuses a day that does not exist every month, bad zones and several senders', () => {
    expect(
      validateSettingsDraft({
        ...valid,
        currency: 'US',
        timeZone: 'Mars/Base',
        dueDayOfMonth: '29',
        senderEmail: 'a@example.com, b@example.com',
        replyToEmail: 'nope',
      })._unsafeUnwrapErr()
    ).toEqual({
      currency: 'invalid-currency',
      timeZone: 'invalid-time-zone',
      dueDayOfMonth: 'invalid-day',
      senderEmail: 'invalid-email',
      replyToEmail: 'invalid-email',
    });
  });
});

describe('parseEmailList', () => {
  it('accepts newline separated lists and an empty list', () => {
    expect(
      parseEmailList('a@example.com\nb@example.com')._unsafeUnwrap()
    ).toHaveLength(2);
    expect(parseEmailList('  ')._unsafeUnwrap()).toEqual([]);
  });
});

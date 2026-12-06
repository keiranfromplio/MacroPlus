// @vitest-environment node
import { describe, expect, it } from 'vitest';
import {
  emptyLineDraft,
  emptyRecurringServiceDraft,
  validateLineDraft,
  validateRecurringServiceDraft,
} from './invoice-drafts';

describe('validateLineDraft', () => {
  const priced = {
    ...emptyLineDraft('labour', 'std'),
    description: 'Onsite support',
    quantity: '1.5',
    unitPrice: '80',
  };

  it('reads a priced line into thousandths and minor units', () => {
    expect(validateLineDraft(priced, 'USD', 'en-US')._unsafeUnwrap()).toEqual({
      kind: 'labour',
      productId: null,
      description: 'Onsite support',
      quantityMilli: 1500,
      unitPriceMinor: 8000,
      taxRateId: 'std',
    });
  });

  it('accepts a free line but refuses a zero quantity and a missing price', () => {
    expect(
      validateLineDraft({ ...priced, unitPrice: '0' }, 'USD', 'en-US').isOk()
    ).toBe(true);
    expect(
      validateLineDraft(
        { ...priced, quantity: '0', unitPrice: '' },
        'USD',
        'en-US'
      )._unsafeUnwrapErr()
    ).toEqual({ quantity: 'not-positive', unitPrice: 'required' });
  });

  it('needs only words on a text line', () => {
    expect(
      validateLineDraft(
        { ...emptyLineDraft('text', null), description: 'Thank you' },
        'USD',
        'en-US'
      )._unsafeUnwrap()
    ).toEqual({ kind: 'text', description: 'Thank you' });
    expect(
      validateLineDraft(
        emptyLineDraft('text', null),
        'USD',
        'en-US'
      )._unsafeUnwrapErr()
    ).toEqual({ description: 'required' });
  });
});

describe('validateRecurringServiceDraft', () => {
  const draft = {
    ...emptyRecurringServiceDraft('2027-02-01'),
    productId: 'prod-1',
  };

  it('needs a product and keeps the end after the start', () => {
    expect(
      validateRecurringServiceDraft(
        { ...draft, productId: null, endDate: '2027-01-01' },
        'USD',
        'en-US'
      )._unsafeUnwrapErr()
    ).toEqual({ productId: 'required', endDate: 'end-before-start' });
  });

  it('reads an override price, and no override as none', () => {
    expect(
      validateRecurringServiceDraft(draft, 'USD', 'en-US')._unsafeUnwrap()
    ).toMatchObject({ priceOverrideMinor: null, quantityMilli: 1000 });
    expect(
      validateRecurringServiceDraft(
        { ...draft, priceOverride: '12.50' },
        'USD',
        'en-US'
      )._unsafeUnwrap()
    ).toMatchObject({ priceOverrideMinor: 1250 });
  });
});

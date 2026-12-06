// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { nextInvoiceDate, type RecurringSchedule } from './recurring';

const schedule = (
  overrides: Partial<RecurringSchedule>
): RecurringSchedule => ({
  interval: 'monthly',
  billInAdvance: false,
  startDate: '2027-02-01',
  endDate: null,
  ...overrides,
});

describe('nextInvoiceDate', () => {
  it('bills in arrears: the first invoice is one interval after the start', () => {
    expect(nextInvoiceDate(schedule({}), '2027-01-01')).toBe('2027-03-01');
    expect(
      nextInvoiceDate(schedule({ interval: 'quarterly' }), '2027-01-01')
    ).toBe('2027-05-01');
    expect(
      nextInvoiceDate(schedule({ interval: 'annual' }), '2027-01-01')
    ).toBe('2028-02-01');
  });

  it('counts a mid-month start from the next first', () => {
    expect(
      nextInvoiceDate(schedule({ startDate: '2027-02-15' }), '2027-01-01')
    ).toBe('2027-04-01');
  });

  it('bills in advance on the first day of the period', () => {
    const advance = schedule({
      billInAdvance: true,
      interval: 'quarterly',
      startDate: '2027-01-01',
    });
    expect(nextInvoiceDate(advance, '2026-12-06')).toBe('2027-01-01');
    expect(nextInvoiceDate(advance, '2027-01-02')).toBe('2027-04-01');
    expect(nextInvoiceDate(advance, '2027-04-01')).toBe('2027-04-01');
  });

  it('keeps stepping by the interval from the start, not from today', () => {
    expect(
      nextInvoiceDate(
        schedule({ interval: 'quarterly', startDate: '2025-01-01' }),
        '2027-02-10'
      )
    ).toBe('2027-04-01');
  });

  it('bills the final period on the first after the end date, then drops off', () => {
    const ending = schedule({ endDate: '2027-04-15' });
    expect(nextInvoiceDate(ending, '2027-04-02')).toBe('2027-05-01');
    expect(nextInvoiceDate(ending, '2027-05-01')).toBe('2027-05-01');
    expect(nextInvoiceDate(ending, '2027-05-02')).toBeNull();
    // A quarter ended mid-way bills on the next first, not at quarter end.
    expect(
      nextInvoiceDate(
        schedule({
          interval: 'quarterly',
          startDate: '2027-01-01',
          endDate: '2027-02-15',
        }),
        '2027-01-01'
      )
    ).toBe('2027-03-01');
  });

  it('bills no advance period that starts after the end date', () => {
    const advance = schedule({
      billInAdvance: true,
      startDate: '2027-01-01',
      endDate: '2027-03-31',
    });
    expect(nextInvoiceDate(advance, '2027-03-01')).toBe('2027-03-01');
    expect(nextInvoiceDate(advance, '2027-03-02')).toBeNull();
  });

  it('has nothing to invoice when it ended before it began', () => {
    expect(
      nextInvoiceDate(
        schedule({ startDate: '2027-03-01', endDate: '2027-02-01' }),
        '2027-01-01'
      )
    ).toBeNull();
  });
});

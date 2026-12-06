// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { todayInTimeZone } from './dates';
import {
  defaultDueDate,
  followedDueDate,
  type InvoiceLine,
  invoiceTotals,
  isEditableStatus,
  lineAmounts,
  nextIssueDate,
  nextIssueDrafts,
} from './invoices';
import type { TaxRate } from './types';

const rates: TaxRate[] = [
  { id: 'std', name: 'Standard', rateBps: 2000 },
  { id: 'red', name: 'Reduced', rateBps: 500 },
];

const priced = (
  unitPriceMinor: number,
  quantityMilli: number,
  taxRateId: string | null
) => ({
  kind: 'product' as InvoiceLine['kind'],
  unitPriceMinor,
  quantityMilli,
  taxRateId,
});

describe('lineAmounts', () => {
  it('rounds a fractional quantity to a minor unit with halves rising', () => {
    // 19.99 x 1.5 = 29.985
    expect(lineAmounts(priced(1999, 1500, null), rates)).toEqual({
      netMinor: 2999,
      taxMinor: 0,
      totalMinor: 2999,
    });
  });

  it('is exact where a float product would not be', () => {
    expect(
      lineAmounts(priced(123_456_789_012, 3333, null), rates).netMinor
    ).toBe(411_481_477_777);
  });

  it('has no amounts on a text line, and no tax for an unknown rate', () => {
    expect(
      lineAmounts({ ...priced(500, 1000, 'std'), kind: 'text' }, rates)
    ).toEqual({ netMinor: 0, taxMinor: 0, totalMinor: 0 });
    expect(lineAmounts(priced(500, 1000, 'gone'), rates).taxMinor).toBe(0);
  });

  it('treats a free line as a real line', () => {
    expect(lineAmounts(priced(0, 2000, 'std'), rates)).toEqual({
      netMinor: 0,
      taxMinor: 0,
      totalMinor: 0,
    });
  });
});

describe('invoiceTotals', () => {
  it('rounds tax on each line, not on the subtotal', () => {
    // Three lines of 3.33 at 20%: each carries 0.67 (0.666 rounded), so tax
    // is 2.01. Rounding the 9.99 subtotal once would give 2.00.
    const totals = invoiceTotals(
      [
        priced(333, 1000, 'std'),
        priced(333, 1000, 'std'),
        priced(333, 1000, 'std'),
      ],
      rates
    );
    expect(totals.subtotalMinor).toBe(999);
    expect(totals.taxMinor).toBe(201);
    expect(totals.totalMinor).toBe(1200);
    expect(totals.lines.map((line) => line.taxMinor)).toEqual([67, 67, 67]);
  });

  it('adds lines at different rates, text lines and untaxed lines', () => {
    const totals = invoiceTotals(
      [
        priced(10_000, 1000, 'std'),
        priced(1999, 3000, 'red'),
        priced(250, 4000, null),
        { ...priced(0, 0, null), kind: 'text' },
      ],
      rates
    );
    expect(totals).toMatchObject({
      subtotalMinor: 10_000 + 5997 + 1000,
      // 2000 + round(299.85) = 300
      taxMinor: 2300,
      totalMinor: 16_997 + 2300,
    });
  });

  it('is zero for an invoice with no lines', () => {
    expect(invoiceTotals([], rates)).toEqual({
      subtotalMinor: 0,
      taxMinor: 0,
      totalMinor: 0,
      lines: [],
    });
  });
});

describe('issue and due dates', () => {
  it('names the next issue date as the first of a month on or after today', () => {
    expect(nextIssueDate('2026-12-06')).toBe('2027-01-01');
    expect(nextIssueDate('2026-12-01')).toBe('2026-12-01');
    expect(nextIssueDate('2026-12-31')).toBe('2027-01-01');
    expect(nextIssueDrafts('2026-12-06')).toEqual({
      status: 'draft',
      issuedFrom: '2027-01-01',
      issuedTo: '2027-01-01',
      companyId: null,
    });
  });

  it('falls due on the team day of the issue month, or the customer day', () => {
    expect(defaultDueDate('2027-03-01', 20, null)).toBe('2027-03-20');
    expect(defaultDueDate('2027-03-01', 20, 5)).toBe('2027-03-05');
    expect(defaultDueDate('2027-02-01', 30, null)).toBe('2027-02-28');
  });

  it('reads today in the team zone, not the viewer zone', () => {
    const instant = new Date('2026-12-31T23:30:00Z');
    expect(todayInTimeZone('Pacific/Auckland', instant)).toBe('2027-01-01');
    expect(todayInTimeZone('America/Los_Angeles', instant)).toBe('2026-12-31');
  });
});

describe('isEditableStatus', () => {
  it('lets only a draft be edited', () => {
    expect(isEditableStatus('draft')).toBe(true);
    expect(isEditableStatus('approved')).toBe(false);
    expect(isEditableStatus('void')).toBe(false);
  });
});

describe('followedDueDate', () => {
  it('moves a default due date with the issue date', () => {
    const current = { issueDate: '2027-03-01', dueDate: '2027-03-20' };
    expect(followedDueDate(current, '2027-04-01', 20, null)).toBe('2027-04-20');
  });

  it('keeps a due date a person chose', () => {
    const current = { issueDate: '2027-03-01', dueDate: '2027-03-27' };
    expect(followedDueDate(current, '2027-04-01', 20, null)).toBe('2027-03-27');
  });

  it('follows the customer day when it has one', () => {
    const current = { issueDate: '2027-03-01', dueDate: '2027-03-05' };
    expect(followedDueDate(current, '2027-04-01', 20, 5)).toBe('2027-04-05');
  });
});

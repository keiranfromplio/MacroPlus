// @vitest-environment node
import { describe, expect, it } from 'vitest';
import {
  currencyDigits,
  formatMoney,
  formatMoneyInput,
  formatQuantityInput,
  formatTaxRate,
  parseMoneyInput,
  parseQuantityInput,
  parseTaxRateInput,
  scaleMinor,
} from './money';

describe('parseMoneyInput', () => {
  it('reads decimals into exact minor units without float error', () => {
    expect(parseMoneyInput('19.99', 'USD', 'en-US')._unsafeUnwrap()).toBe(1999);
    expect(parseMoneyInput('0.07', 'USD', 'en-US')._unsafeUnwrap()).toBe(7);
    expect(parseMoneyInput('1,234.50', 'USD', 'en-US')._unsafeUnwrap()).toBe(
      123450
    );
    expect(parseMoneyInput('$12', 'USD', 'en-US')._unsafeUnwrap()).toBe(1200);
  });

  it('follows the currency exponent', () => {
    expect(currencyDigits('JPY')).toBe(0);
    expect(currencyDigits('KWD')).toBe(3);
    expect(parseMoneyInput('1500', 'JPY', 'en-US')._unsafeUnwrap()).toBe(1500);
    expect(parseMoneyInput('1.234', 'KWD', 'en-US')._unsafeUnwrap()).toBe(1234);
  });

  it('uses the locale separators', () => {
    expect(parseMoneyInput('1.234,5', 'EUR', 'de-DE')._unsafeUnwrap()).toBe(
      123450
    );
    expect(parseMoneyInput('12,50', 'EUR', 'de-DE')._unsafeUnwrap()).toBe(1250);
  });

  it('refuses rather than rounds or guesses', () => {
    expect(parseMoneyInput('', 'USD', 'en-US')._unsafeUnwrapErr()).toBe(
      'empty'
    );
    expect(parseMoneyInput('-5', 'USD', 'en-US')._unsafeUnwrapErr()).toBe(
      'negative'
    );
    expect(parseMoneyInput('1.005', 'USD', 'en-US')._unsafeUnwrapErr()).toBe(
      'too-many-decimals'
    );
    expect(parseMoneyInput('2.500', 'USD', 'en-US')._unsafeUnwrap()).toBe(250);
    // "1,5" in a comma-grouping locale is not 15.
    expect(parseMoneyInput('1,5', 'USD', 'en-US')._unsafeUnwrapErr()).toBe(
      'invalid'
    );
    expect(parseMoneyInput('1.5', 'EUR', 'de-DE')._unsafeUnwrapErr()).toBe(
      'invalid'
    );
    expect(parseMoneyInput('abc', 'USD', 'en-US')._unsafeUnwrapErr()).toBe(
      'invalid'
    );
    expect(
      parseMoneyInput('99999999999999999', 'USD', 'en-US')._unsafeUnwrapErr()
    ).toBe('too-large');
  });

  it('round-trips what it formats for editing', () => {
    for (const minor of [0, 5, 1250, 123456789]) {
      const text = formatMoneyInput(minor, 'USD', 'en-US');
      expect(parseMoneyInput(text, 'USD', 'en-US')._unsafeUnwrap()).toBe(minor);
    }
    const german = formatMoneyInput(123450, 'EUR', 'de-DE');
    expect(german).toBe('1234,50');
    expect(parseMoneyInput(german, 'EUR', 'de-DE')._unsafeUnwrap()).toBe(
      123450
    );
  });
});

describe('formatMoney', () => {
  it('shows minor units in the currency', () => {
    expect(formatMoney(1250, 'USD', 'en-US')).toBe('$12.50');
    expect(formatMoney(1500, 'JPY', 'en-US')).toBe('¥1,500');
  });
});

describe('tax rates', () => {
  it('stores basis points', () => {
    expect(parseTaxRateInput('20', 'en-US')._unsafeUnwrap()).toBe(2000);
    expect(parseTaxRateInput('7.25%', 'en-US')._unsafeUnwrap()).toBe(725);
    expect(parseTaxRateInput('0', 'en-US')._unsafeUnwrap()).toBe(0);
  });

  it('refuses more than two decimals and more than 100%', () => {
    expect(parseTaxRateInput('7.255', 'en-US')._unsafeUnwrapErr()).toBe(
      'too-many-decimals'
    );
    expect(parseTaxRateInput('100.01', 'en-US')._unsafeUnwrapErr()).toBe(
      'too-large'
    );
  });

  it('displays whole and fractional rates', () => {
    expect(formatTaxRate(2000, 'en-US')).toBe('20%');
    expect(formatTaxRate(725, 'en-US')).toBe('7.25%');
  });
});

describe('scaleMinor', () => {
  it('rounds halves away from zero in exact integer arithmetic', () => {
    expect(scaleMinor(2999, 1500, 1000)).toBe(4499);
    expect(scaleMinor(5, 1, 2)).toBe(3);
    expect(scaleMinor(-5, 1, 2)).toBe(-3);
    expect(scaleMinor(199, 1, 1000)).toBe(0);
    expect(scaleMinor(9_007_199_254_740_991, 1000, 1000)).toBe(
      9_007_199_254_740_991
    );
  });
});

describe('quantities', () => {
  it('count thousandths and refuse a fourth decimal', () => {
    expect(parseQuantityInput('1.5', 'en-US')._unsafeUnwrap()).toBe(1500);
    expect(parseQuantityInput('0.001', 'en-US')._unsafeUnwrap()).toBe(1);
    expect(parseQuantityInput('1.0005', 'en-US')._unsafeUnwrapErr()).toBe(
      'too-many-decimals'
    );
    expect(formatQuantityInput(1500, 'en-US')).toBe('1.5');
    expect(formatQuantityInput(1000, 'en-US')).toBe('1');
  });
});

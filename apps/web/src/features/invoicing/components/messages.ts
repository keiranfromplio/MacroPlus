import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import type { InvoicingFailureKind } from '../context/sources';
import type { FieldError, FieldErrors } from '../core/validation';

export function fieldErrorMessage(error: FieldError): string {
  return match(error)
    .with('required', () => t('invoicing.errorRequired'))
    .with('invalid', () => t('invoicing.errorInvalid'))
    .with('negative', () => t('invoicing.errorNegative'))
    .with('too-many-decimals', () => t('invoicing.errorTooManyDecimals'))
    .with('too-large', () => t('invoicing.errorTooLarge'))
    .with('invalid-email', () => t('invoicing.errorInvalidEmail'))
    .with('invalid-day', () => t('invoicing.errorInvalidDay'))
    .with('invalid-currency', () => t('invoicing.errorInvalidCurrency'))
    .with('invalid-time-zone', () => t('invoicing.errorInvalidTimeZone'))
    .exhaustive();
}

export function failureMessage(kind: InvoicingFailureKind): string {
  return match(kind)
    .with('forbidden', () => t('invoicing.failureForbidden'))
    .with('not-found', () => t('invoicing.failureNotFound'))
    .with('conflict', () => t('invoicing.failureConflict'))
    .with('invalid', () => t('invoicing.failureInvalid'))
    .with('unavailable', () => t('invoicing.failureUnavailable'))
    .exhaustive();
}

/** The worded error for one field of a form, if it has one. */
export function fieldMessage<Field extends string>(
  errors: FieldErrors<Field>,
  field: Field
): string | undefined {
  const error = errors[field];
  return error ? fieldErrorMessage(error) : undefined;
}

/** The worded reason a save was refused, if it was. */
export function failureText(
  failure: { kind: InvoicingFailureKind } | undefined
): string | undefined {
  return failure ? failureMessage(failure.kind) : undefined;
}

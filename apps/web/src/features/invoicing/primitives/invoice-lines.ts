import { createSignal } from 'solid-js';
import { createStore } from 'solid-js/store';
import {
  emptyLineDraft,
  type InvoiceLineDraft,
  type InvoiceLineField,
  lineToDraft,
  validateLineDraft,
} from '../core/invoice-drafts';
import type { InvoiceLine, InvoiceLineInput } from '../core/invoices';
import type { FieldErrors } from '../core/validation';
import { createDraftForm, type DraftForm } from './draft-form';
import type { InvoiceEditor } from './invoice-editor';

/** The add-labour and add-text dialogs' form. */
export function createAddLineForm(options: {
  kind: 'labour' | 'text';
  editor: InvoiceEditor;
  currency: string;
  locale: string;
  defaultTaxRateId: string | null;
  invoiceId: string;
  onSaved(): void;
}): DraftForm<InvoiceLineDraft, InvoiceLineField> {
  return createDraftForm({
    initial: emptyLineDraft(options.kind, options.defaultTaxRateId),
    validate: (draft: InvoiceLineDraft) =>
      validateLineDraft(draft, options.currency, options.locale),
    save: (input: InvoiceLineInput) => options.editor.addLine(input),
    trace: `invoicing.invoice.add_${options.kind}_line`,
    attributes: { invoiceId: options.invoiceId },
    onSaved: options.onSaved,
  });
}

export type LineEditor = {
  /** What a field shows: what was typed in it, else what the line holds. */
  value(field: keyof InvoiceLineDraft): string;
  type(field: keyof InvoiceLineDraft, text: string): void;
  errors(): FieldErrors<InvoiceLineField>;
  /** Sends what was typed, if anything, once it validates. */
  commit(): Promise<void>;
};

/**
 * One line row's fields. The text is derived, not copied: a field shows what
 * was typed in it until it is saved, then reads from the line again, so a
 * reload after a conflict shows the invoice and not stale typing.
 */
export function createLineEditor(options: {
  line: () => InvoiceLine;
  currency: string;
  locale: string;
  editor: InvoiceEditor;
}): LineEditor {
  const [typed, setTyped] = createStore<Partial<InvoiceLineDraft>>({});
  const [errors, setErrors] = createSignal<FieldErrors<InvoiceLineField>>({});
  const held = () =>
    lineToDraft(options.line(), options.currency, options.locale);

  return {
    value: (field) => typed[field] ?? String(held()[field] ?? ''),
    type: (field, text) => {
      setTyped(field, text as never);
      setErrors({});
    },
    errors,
    commit: async () => {
      if (Object.keys(typed).length === 0) return;
      const draft = { ...held(), ...typed };
      const input = validateLineDraft(draft, options.currency, options.locale);
      if (input.isErr()) {
        setErrors(input.error);
        return;
      }
      const unchanged =
        JSON.stringify(input.value) ===
        JSON.stringify(
          validateLineDraft(held(), options.currency, options.locale).unwrapOr(
            null
          )
        );
      if (!unchanged)
        await options.editor.updateLine(options.line().id, input.value);
      // Saved, refused or unchanged: the line is the truth again.
      setTyped({
        description: undefined,
        quantity: undefined,
        unitPrice: undefined,
        taxRateId: undefined,
      });
      setErrors({});
    },
  };
}

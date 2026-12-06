import { beginInteraction } from '@app/observability/flow';
import type { Result } from 'neverthrow';
import { type Accessor, createSignal } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import type { InvoicingFailure } from '../context/sources';
import type { FieldErrors } from '../core/validation';

export type DraftForm<Draft extends object, Field extends string> = {
  draft: Draft;
  setField<K extends keyof Draft>(key: K, value: Draft[K]): void;
  errors: Accessor<FieldErrors<Field>>;
  /** Why the last save was refused by the server; cleared by the next edit. */
  failure: Accessor<InvoicingFailure | undefined>;
  isSaving: Accessor<boolean>;
  /** Validates, then saves; true when the save went through. */
  submit(): Promise<boolean>;
  /** Replaces the draft, e.g. to start over after a save. */
  reset(draft: Draft): void;
};

/**
 * Form state for one editable record: the draft the person is typing, the
 * field errors from validating it, and the save. `trace` names the
 * interaction a save opens (ids and counts only as `attributes`).
 */
export function createDraftForm<
  Draft extends object,
  Input,
  Field extends string,
  Saved,
>(options: {
  initial: Draft;
  validate(draft: Draft): Result<Input, FieldErrors<Field>>;
  save(input: Input): Promise<Result<Saved, InvoicingFailure>>;
  trace: string;
  attributes?: Record<string, string | number | boolean>;
  onSaved?(saved: Saved): void;
}): DraftForm<Draft, Field> {
  const [draft, setDraft] = createStore<Draft>(options.initial);
  const [errors, setErrors] = createSignal<FieldErrors<Field>>({});
  const [failure, setFailure] = createSignal<InvoicingFailure>();
  const [isSaving, setSaving] = createSignal(false);

  const setField = <K extends keyof Draft>(key: K, value: Draft[K]) => {
    setDraft(key as never, value as never);
    setFailure(undefined);
    if (Object.keys(errors()).length > 0) {
      setErrors((current) => {
        const next = { ...current };
        delete next[key as unknown as Field];
        return next;
      });
    }
  };

  const submit = async () => {
    if (isSaving()) return false;
    const input = options.validate(draft);
    if (input.isErr()) {
      const found = input.error;
      setErrors(() => found);
      return false;
    }
    setErrors({});
    setFailure(undefined);
    setSaving(true);
    const interaction = beginInteraction(options.trace, {
      attributes: options.attributes,
    });
    try {
      const saved = await options.save(input.value);
      if (saved.isErr()) {
        setFailure(saved.error);
        return false;
      }
      options.onSaved?.(saved.value);
      return true;
    } finally {
      interaction.end();
      setSaving(false);
    }
  };

  return {
    draft,
    setField,
    errors,
    failure,
    isSaving,
    submit,
    reset: (next) => {
      setDraft(reconcile(next));
      setErrors({});
      setFailure(undefined);
    },
  };
}

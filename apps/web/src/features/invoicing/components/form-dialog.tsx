import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { ActionDialogShell, Button, Dialog } from '@ui';
import { type JSX, Show } from 'solid-js';
import { FormFailure } from './list-state';

/**
 * A dialog around one form: the title, the fields, a save that stays
 * disabled while saving, and the reason a save was refused.
 */
export function FormDialog(props: {
  title: string;
  description?: string;
  isSaving: boolean;
  failure?: string;
  submitLabel?: string;
  onSubmit(): Promise<unknown>;
  onClose(): void;
  children: JSX.Element;
}) {
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !props.isSaving) props.onClose();
      }}
      position="center"
      class="ph-no-capture w-120"
      visibleScrim
    >
      <ActionDialogShell>
        <form
          class="flex min-h-0 flex-col"
          aria-busy={props.isSaving}
          onSubmit={(event) => {
            event.preventDefault();
            fireAndForget(props.onSubmit(), 'invoicing.form');
          }}
        >
          <ActionDialogShell.Body>
            <ActionDialogShell.Header>
              <ActionDialogShell.Title>{props.title}</ActionDialogShell.Title>
              <Show when={props.description}>
                <ActionDialogShell.Description>
                  {props.description}
                </ActionDialogShell.Description>
              </Show>
            </ActionDialogShell.Header>
            <div class="flex flex-col gap-4">{props.children}</div>
            <Show when={props.failure}>
              {(message) => <FormFailure message={message()} />}
            </Show>
          </ActionDialogShell.Body>
          <ActionDialogShell.Footer>
            <Button
              type="button"
              variant="ghost"
              disabled={props.isSaving}
              onClick={props.onClose}
            >
              {t('invoicing.cancel')}
            </Button>
            <Button type="submit" variant="primary" disabled={props.isSaving}>
              {props.isSaving
                ? t('invoicing.saving')
                : (props.submitLabel ?? t('invoicing.save'))}
            </Button>
          </ActionDialogShell.Footer>
        </form>
      </ActionDialogShell>
    </Dialog>
  );
}

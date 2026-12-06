import { t } from '@app/lib/i18n';
import { ActionDialogShell, Button, Dialog } from '@ui';
import { For, Match, Show, Switch } from 'solid-js';
import type { CompanyRef } from '../core/types';
import { FormFailure } from './list-state';
import { SearchField } from './search-field';

/** Choose a CRM company to set up billing for. */
export function CompanyPickerDialog(props: {
  /** Replaces "Set up billing" when the picker is for something else. */
  title?: string;
  description?: string;
  search: string;
  onSearch(search: string): void;
  companies: CompanyRef[];
  isLoading: boolean;
  isError: boolean;
  isSaving?: boolean;
  failure?: string;
  onPick(companyId: string): void;
  onClose(): void;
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
        <ActionDialogShell.Body>
          <ActionDialogShell.Header>
            <ActionDialogShell.Title>
              {props.title ?? t('invoicing.setUpBilling')}
            </ActionDialogShell.Title>
            <ActionDialogShell.Description>
              {props.description ?? t('invoicing.pickerDescription')}
            </ActionDialogShell.Description>
          </ActionDialogShell.Header>
          <SearchField
            label={t('invoicing.pickerSearch')}
            value={props.search}
            onChange={props.onSearch}
          />
          <div
            class="max-h-72 min-h-24 overflow-y-auto"
            aria-busy={props.isLoading}
          >
            <Switch>
              <Match when={props.isError}>
                <p class="px-3 py-2 text-sm text-ink-muted">
                  {t('invoicing.pickerError')}
                </p>
              </Match>
              <Match when={!props.isLoading && props.companies.length === 0}>
                <p class="px-3 py-2 text-sm text-ink-muted">
                  {t('invoicing.pickerEmpty')}
                </p>
              </Match>
              <Match when>
                <For each={props.companies}>
                  {(company) => (
                    <button
                      type="button"
                      class="flex w-full min-w-0 flex-col items-start rounded-lg px-3 py-2 text-left hover:bg-hover disabled:opacity-50"
                      disabled={props.isSaving}
                      onClick={() => props.onPick(company.id)}
                    >
                      <span class="max-w-full truncate text-sm text-ink">
                        {company.name}
                      </span>
                      <Show when={company.domain}>
                        <span class="max-w-full truncate text-xs text-ink-muted">
                          {company.domain}
                        </span>
                      </Show>
                    </button>
                  )}
                </For>
              </Match>
            </Switch>
          </div>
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
        </ActionDialogShell.Footer>
      </ActionDialogShell>
    </Dialog>
  );
}

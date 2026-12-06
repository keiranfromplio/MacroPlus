import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { Match, Switch } from 'solid-js';
import { createRecurringPage } from '../primitives/recurring-page';
import {
  EndServiceDialog,
  RecurringServiceDialog,
} from './recurring-service-dialog';
import { RecurringList } from './shared/recurring-list';

/** A customer's Recurring services tab on a computer: add, edit and end. */
export function CustomerRecurring(props: { companyId: string }) {
  const page = createRecurringPage(() => props.companyId);
  const ready = () => {
    const view = page.view();
    return view.t === 'ready' ? view : undefined;
  };
  return (
    <>
      <RecurringList
        page={page}
        editable
        action={
          <Button
            variant="primary"
            disabled={ready() === undefined}
            onClick={page.startNew}
          >
            {t('invoicing.addService')}
          </Button>
        }
      />
      <Switch>
        <Match when={ready()}>
          {(view) => {
            const editing = () => page.editing();
            const service = () => {
              const current = editing();
              return current.t === 'edit' || current.t === 'end'
                ? current.service
                : undefined;
            };
            return (
              <Switch>
                <Match when={editing().t === 'new'}>
                  <RecurringServiceDialog
                    companyId={props.companyId}
                    service={undefined}
                    currency={view().currency}
                    timeZone={view().timeZone}
                    onClose={page.closeEditor}
                  />
                </Match>
                <Match when={editing().t === 'edit' && service()}>
                  {(current) => (
                    <RecurringServiceDialog
                      companyId={props.companyId}
                      service={current()}
                      currency={view().currency}
                      timeZone={view().timeZone}
                      onClose={page.closeEditor}
                    />
                  )}
                </Match>
                <Match when={editing().t === 'end' && service()}>
                  {(current) => (
                    <EndServiceDialog
                      companyId={props.companyId}
                      service={current()}
                      today={view().today}
                      onClose={page.closeEditor}
                    />
                  )}
                </Match>
              </Switch>
            );
          }}
        </Match>
      </Switch>
    </>
  );
}

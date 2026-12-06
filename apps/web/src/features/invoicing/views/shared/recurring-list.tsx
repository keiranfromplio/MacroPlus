import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { For, type JSX, Match, Switch } from 'solid-js';
import { RecurringRow } from '../../components/invoice-rows';
import {
  BillingEmpty,
  BillingError,
  BillingLoading,
} from '../../components/list-state';
import type { RecurringPage } from '../../primitives/recurring-page';

/**
 * A customer's recurring services with what each charges and when it is next
 * due. The desktop view passes `editable` and the add control as `action`.
 */
export function RecurringList(props: {
  page: RecurringPage;
  editable?: boolean;
  action?: JSX.Element;
}) {
  usePending('invoicing.recurring', () => props.page.view().t === 'loading');
  const view = () => props.page.view();
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <Switch>
        <Match when={view().t === 'loading'}>
          <BillingLoading />
        </Match>
        <Match when={view().t === 'error'}>
          <BillingError onRetry={props.page.refetch} />
        </Match>
        <Match when={view().t === 'no-currency'}>
          <BillingEmpty title={t('invoicing.recurringNeedsSetup')} />
        </Match>
        <Match when>
          {(() => {
            const current = view();
            if (current.t !== 'ready') return null;
            return (
              <>
                <div class="flex items-center justify-between gap-2 px-3">
                  <p class="text-xs text-ink-muted">
                    {t('invoicing.serviceCount', {
                      count: current.rows.length,
                    })}
                  </p>
                  {props.action}
                </div>
                <Switch>
                  <Match when={current.rows.length === 0}>
                    <BillingEmpty
                      title={t('invoicing.recurringEmpty')}
                      description={
                        props.editable
                          ? t('invoicing.recurringEmptyDetail')
                          : undefined
                      }
                    />
                  </Match>
                  <Match when>
                    <div class="min-h-0 flex-1 overflow-y-auto">
                      <For each={current.rows}>
                        {(row) => (
                          <RecurringRow
                            row={row}
                            currency={current.currency}
                            onEdit={
                              props.editable
                                ? () => props.page.startEdit(row.service)
                                : undefined
                            }
                            onEnd={
                              props.editable
                                ? () => props.page.startEnd(row.service)
                                : undefined
                            }
                          />
                        )}
                      </For>
                    </div>
                  </Match>
                </Switch>
              </>
            );
          })()}
        </Match>
      </Switch>
    </div>
  );
}

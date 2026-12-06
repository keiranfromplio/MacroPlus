import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { For, type JSX, Match, Switch } from 'solid-js';
import { BillingEmpty } from '../../components/list-state';
import { SiteRow } from '../../components/rows';
import type { CustomerSite } from '../../core/types';
import type { SitesPage } from '../../primitives/sites-page';
import { ReadBoundary } from './read-boundary';

/** A customer's sites; edit and remove appear only when handlers are given. */
export function SitesList(props: {
  page: SitesPage;
  action?: JSX.Element;
  onEdit?(site: CustomerSite): void;
  onRemove?(site: CustomerSite): void;
}) {
  usePending('invoicing.sites', () => props.page.list().t === 'loading');
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      {props.action}
      <ReadBoundary view={props.page.list()} onRetry={props.page.refetch}>
        {(sites) => (
          <Switch>
            <Match when={sites().length === 0}>
              <BillingEmpty
                title={t('invoicing.sitesEmpty')}
                description={
                  props.action ? t('invoicing.sitesEmptyDetail') : undefined
                }
              />
            </Match>
            <Match when>
              <div class="min-h-0 flex-1 overflow-y-auto">
                <For each={sites()}>
                  {(site) => (
                    <SiteRow
                      site={site}
                      onEdit={
                        props.onEdit ? () => props.onEdit?.(site) : undefined
                      }
                      onRemove={
                        props.onRemove
                          ? () => props.onRemove?.(site)
                          : undefined
                      }
                    />
                  )}
                </For>
              </div>
            </Match>
          </Switch>
        )}
      </ReadBoundary>
    </div>
  );
}

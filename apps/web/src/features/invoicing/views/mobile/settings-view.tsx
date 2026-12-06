import { formatLocale, t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { For, Show } from 'solid-js';
import { DetailRow } from '../../components/rows';
import { formatTaxRate } from '../../core/money';
import { createSettingsPage } from '../../primitives/settings-page';
import { ReadBoundary } from '../shared/read-boundary';

/** The Settings tab on a touch device: what is saved, read-only. */
export function MobileSettingsView() {
  const page = createSettingsPage();
  usePending('invoicing.settings', () => page.settings().t === 'loading');
  const text = (value: string | null) =>
    value === null || value === '' ? t('invoicing.notSet') : value;
  const rates = () => {
    const current = page.taxRates();
    return current.t === 'ready' ? current.data : [];
  };
  return (
    <ReadBoundary view={page.settings()} onRetry={page.refetch}>
      {(settings) => (
        <div class="min-h-0 flex-1 overflow-y-auto">
          <DetailRow
            label={t('invoicing.enableBilling')}
            value={settings().enabled ? t('invoicing.on') : t('invoicing.off')}
          />
          <DetailRow
            label={t('invoicing.currency')}
            value={text(settings().currency)}
          />
          <DetailRow
            label={t('invoicing.timeZone')}
            value={text(settings().timeZone)}
          />
          <DetailRow
            label={t('invoicing.defaultTaxRate')}
            value={(() => {
              const rate = rates().find(
                (candidate) => candidate.id === settings().defaultTaxRateId
              );
              return rate
                ? `${rate.name} (${formatTaxRate(rate.rateBps, formatLocale())})`
                : t('invoicing.noTaxRate');
            })()}
          />
          <DetailRow
            label={t('invoicing.numberPrefix')}
            value={text(settings().numberPrefix)}
          />
          <DetailRow
            label={t('invoicing.dueDay')}
            value={String(settings().dueDayOfMonth)}
          />
          <DetailRow
            label={t('invoicing.senderName')}
            value={text(settings().senderName)}
          />
          <DetailRow
            label={t('invoicing.senderEmail')}
            value={text(settings().senderEmail)}
          />
          <DetailRow
            label={t('invoicing.replyToEmail')}
            value={text(settings().replyToEmail)}
          />
          <DetailRow
            label={t('invoicing.introText')}
            value={text(settings().introText)}
          />
          <DetailRow
            label={t('invoicing.footerText')}
            value={text(settings().footerText)}
          />
          <DetailRow
            label={t('invoicing.paymentDetails')}
            value={text(settings().paymentDetails)}
          />
          <Show when={rates().length > 0}>
            <h3 class="px-3 pt-4 text-sm font-medium text-ink">
              {t('invoicing.settingsTaxRates')}
            </h3>
            <For each={rates()}>
              {(rate) => (
                <DetailRow
                  label={rate.name}
                  value={formatTaxRate(rate.rateBps, formatLocale())}
                />
              )}
            </For>
          </Show>
        </div>
      )}
    </ReadBoundary>
  );
}

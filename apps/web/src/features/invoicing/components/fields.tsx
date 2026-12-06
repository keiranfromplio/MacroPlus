import { TimezoneSelect } from '@app/components/timezone-select/TimezoneSelect';
import { timezoneOptions } from '@app/components/timezone-select/timezone-options';
import { DatePicker, Select, TextField, ToggleSwitch } from '@ui';
import { Show } from 'solid-js';

type Option<Value extends string> = { value: Value; label: string };

/** A labelled single-line text field with its error and hint. */
export function TextInput(props: {
  label: string;
  value: string;
  onChange(value: string): void;
  error?: string;
  hint?: string;
  placeholder?: string;
  inputMode?: 'text' | 'decimal' | 'numeric' | 'email';
  disabled?: boolean;
  autofocus?: boolean;
  /** Keeps the label for screen readers only, for fields inside a table row. */
  hideLabel?: boolean;
  onBlur?(): void;
  onEnter?(): void;
}) {
  return (
    <TextField
      value={props.value}
      onChange={props.onChange}
      validationState={props.error ? 'invalid' : 'valid'}
      disabled={props.disabled}
    >
      <TextField.Label class={props.hideLabel ? 'sr-only' : undefined}>
        {props.label}
      </TextField.Label>
      <TextField.Input
        placeholder={props.placeholder}
        inputMode={props.inputMode}
        autofocus={props.autofocus}
        onBlur={props.onBlur}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key === 'Enter' && props.onEnter) {
            event.preventDefault();
            props.onEnter();
          }
        }}
      />
      <Show when={props.hint && !props.error}>
        <p class="text-xs text-ink-muted">{props.hint}</p>
      </Show>
      <TextField.ErrorMessage>{props.error}</TextField.ErrorMessage>
    </TextField>
  );
}

/** A labelled multi-line text field. */
export function TextAreaInput(props: {
  label: string;
  value: string;
  onChange(value: string): void;
  error?: string;
  hint?: string;
  disabled?: boolean;
}) {
  return (
    <TextField
      value={props.value}
      onChange={props.onChange}
      validationState={props.error ? 'invalid' : 'valid'}
      disabled={props.disabled}
    >
      <TextField.Label>{props.label}</TextField.Label>
      <TextField.TextArea autoResize />
      <Show when={props.hint && !props.error}>
        <p class="text-xs text-ink-muted">{props.hint}</p>
      </Show>
      <TextField.ErrorMessage>{props.error}</TextField.ErrorMessage>
    </TextField>
  );
}

/** A labelled choice among a few options. */
export function SelectInput<Value extends string>(props: {
  label: string;
  value: Value;
  options: Option<Value>[];
  onChange(value: Value): void;
  error?: string;
  disabled?: boolean;
  hideLabel?: boolean;
}) {
  return (
    <div class="flex min-w-0 flex-col gap-1.5">
      <span class={props.hideLabel ? 'sr-only' : 'text-sm text-ink'}>
        {props.label}
      </span>
      <Select<Option<Value>>
        options={props.options}
        optionValue="value"
        optionTextValue="label"
        value={props.options.find((option) => option.value === props.value)}
        onChange={(option) => option && props.onChange(option.value)}
        disabled={props.disabled}
        modal={false}
      >
        <Select.Label class="sr-only">{props.label}</Select.Label>
        <Select.Trigger
          aria-label={props.label}
          aria-invalid={props.error ? true : undefined}
        >
          <Select.Value<Option<Value>>>
            {(state) => state.selectedOption()?.label}
          </Select.Value>
          <Select.Icon />
        </Select.Trigger>
        <Select.Content portalScope="local">
          <Select.Listbox />
        </Select.Content>
      </Select>
      <Show when={props.error}>
        <p role="alert" class="text-xs text-failure">
          {props.error}
        </p>
      </Show>
    </div>
  );
}

/** A label with a switch and an optional explanation. */
export function SwitchField(props: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange(checked: boolean): void;
  disabled?: boolean;
}) {
  return (
    <div class="flex items-start justify-between gap-4">
      <div class="min-w-0">
        <div class="text-sm text-ink">{props.label}</div>
        <Show when={props.hint}>
          <div class="text-xs text-ink-muted">{props.hint}</div>
        </Show>
      </div>
      <ToggleSwitch
        size="md"
        label={props.label}
        labelClass="sr-only"
        checked={props.checked}
        onChange={props.onChange}
        disabled={props.disabled}
      />
    </div>
  );
}

/** A labelled time zone choice. */
export function TimeZoneInput(props: {
  label: string;
  value: string;
  onChange(zone: string): void;
  error?: string;
  disabled?: boolean;
}) {
  return (
    <div class="flex min-w-0 flex-col gap-1.5">
      <span class="text-sm text-ink">{props.label}</span>
      <fieldset disabled={props.disabled} class="min-w-0">
        <TimezoneSelect
          value={props.value}
          onChange={props.onChange}
          options={timezoneOptions()}
          disabled={props.disabled}
        />
      </fieldset>
      <Show when={props.error}>
        <p role="alert" class="text-xs text-failure">
          {props.error}
        </p>
      </Show>
    </div>
  );
}

/** A labelled date, typed or picked, as YYYY-MM-DD. */
export function DateInput(props: {
  label: string;
  value: string;
  onChange(value: string): void;
  error?: string;
  disabled?: boolean;
  hideLabel?: boolean;
  hint?: string;
}) {
  return (
    <div class="flex min-w-0 flex-col gap-1.5">
      <span class={props.hideLabel ? 'sr-only' : 'text-sm text-ink'}>
        {props.label}
      </span>
      <DatePicker
        aria-label={props.label}
        value={props.value}
        onChange={props.onChange}
        disabled={props.disabled}
      />
      <Show when={props.hint && !props.error}>
        <p class="text-xs text-ink-muted">{props.hint}</p>
      </Show>
      <Show when={props.error}>
        <p role="alert" class="text-xs text-failure">
          {props.error}
        </p>
      </Show>
    </div>
  );
}

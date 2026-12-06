import { Input } from '@ui';

export function SearchField(props: {
  label: string;
  value: string;
  onChange(value: string): void;
}) {
  return (
    <Input
      type="search"
      aria-label={props.label}
      placeholder={props.label}
      value={props.value}
      onInput={(event) => props.onChange(event.currentTarget.value)}
    />
  );
}

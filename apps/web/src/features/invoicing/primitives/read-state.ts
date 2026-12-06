import type { InvoicingRead } from '../context/sources';

/** What a list or page shows for one read: the first load, a failure, or data. */
export type ReadView<T> =
  | { t: 'loading' }
  | { t: 'error' }
  | { t: 'ready'; data: T };

export function readView<T>(read: InvoicingRead<T>): ReadView<T> {
  const data = read.data();
  if (data !== undefined) return { t: 'ready', data };
  return read.isError() ? { t: 'error' } : { t: 'loading' };
}

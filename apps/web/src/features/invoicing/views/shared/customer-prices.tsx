import { createPricesPage } from '../../primitives/prices-page';
import { PricesList } from './prices-list';

/** A customer's Prices sub-tab; editable only where the view allows it. */
export function CustomerPrices(props: {
  companyId: string;
  editable?: boolean;
}) {
  const page = createPricesPage(() => props.companyId);
  return <PricesList page={page} editable={props.editable} />;
}

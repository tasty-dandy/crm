import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { Event } from "../../api/types/Event.ts";
import type { ToldProps } from "../../core/module.ts";
import { useCountryName } from "../../core/countries.ts";
import { History } from "../records/History.tsx";
import { propertiesOf } from "../records/kind.ts";
import { OwnerCard, useMemberNames } from "../records/owner.tsx";
import { RecordProperties } from "../records/RecordPage.tsx";
import { drawn, type OwnProps, suppliedBy } from "../records/supplied.tsx";
import { useTablesOf } from "../linked/tables.ts";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { useTypeNames } from "../schemas/typeLists.ts";
import { RecordRelations } from "../relations/RecordRelations.tsx";
import { RecordWorkflows } from "../workflows/RecordWorkflows.tsx";
import { Addresses } from "./Addresses.tsx";
import { describe, ownWords } from "./changes.ts";
import { useIndustryNames } from "./industries.ts";
import { ACCOUNTS, ADDRESS_TYPES } from "./kind.ts";

type Props = OwnProps<AccountDetail>;

const Properties = ({ record, schemas, frozen }: Props) => (
  <RecordProperties kind={ACCOUNTS} record={record} schemas={schemas} frozen={frozen} />
);

const PostalAddresses = ({ record, schemas, frozen }: Props) => (
  <Addresses account={record} frozen={frozen} schemas={schemas} />
);

const Owner = ({ record }: Props) => (
  <OwnerCard label={ACCOUNTS.labels.assigned_user_id} id={record.assigned_user_id} />
);

/** How a line of the history of one of them is told. */
function useTelling(schemas: ExtendedSchema[]) {
  const member = useMemberNames();
  const industry = useIndustryNames().full;
  const addressType = useTypeNames(ADDRESS_TYPES);
  const country = useCountryName();
  const own = ownWords({ member, industry, country });
  const linked = useTablesOf(ACCOUNTS);
  const words = { schemas, fields: propertiesOf(ACCOUNTS, schemas), linked, own, member };
  return (event: Event) => describe(event, words, { member, addressType, industry, country });
}

const Changes = ({ record, at, schemas }: Props) => (
  <History kind={ACCOUNTS} id={record.id} at={at} describe={useTelling(schemas)} />
);

const NONE: ExtendedSchema[] = [];

/** The same in the history of another record. */
export function Told({ event, children }: ToldProps) {
  return children(useTelling(useSchemas().data ?? NONE)(event));
}

const Relations = (props: Props) => <RecordRelations kind={ACCOUNTS} {...props} />;

const Workflows = (props: Props) => <RecordWorkflows kind={ACCOUNTS} {...props} />;

/** What this block puts on its own page, by key on the server. */
const OWN = {
  "accounts.properties": Properties,
  "accounts.addresses": PostalAddresses,
  "accounts.owner": Owner,
  "accounts.history": Changes,
  "relations.account": Relations,
  "workflows.account": Workflows,
};

/** On the page of an account, which has already read it. */
export const ownWidgets = (props: Props) => drawn(OWN, props);

export const supplied = suppliedBy(ACCOUNTS, OWN);

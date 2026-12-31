import type { ReactNode } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import { useCountryName } from "../../core/countries.ts";
import type { ScreenModule, SuppliedProps } from "../../core/module.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { History } from "../records/History.tsx";
import { propertiesOf } from "../records/kind.ts";
import { useRecordLock } from "../records/lock.tsx";
import { OwnerCard, useMemberNames } from "../records/owner.tsx";
import { useRecord } from "../records/queries.ts";
import { RecordProperties, type RecordProps } from "../records/RecordPage.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { useTablesOf } from "../linked/tables.ts";
import { useTypeNames } from "../schemas/typeLists.ts";
import { Addresses } from "./Addresses.tsx";
import { describe, ownWords } from "./changes.ts";
import { useIndustryNames } from "./industries.ts";
import { ACCOUNTS, ADDRESS_TYPES } from "./kind.ts";

type Props = RecordProps<AccountDetail> & { frozen: boolean };

const Properties = ({ record, schemas, frozen }: Props) => (
  <RecordProperties kind={ACCOUNTS} record={record} schemas={schemas} frozen={frozen} />
);

const PostalAddresses = ({ record, schemas, frozen }: Props) => (
  <Addresses
    account={record}
    frozen={frozen}
    locked={useRecordLock(ACCOUNTS)}
    schemas={schemas}
  />
);

const Owner = ({ record }: Props) => (
  <OwnerCard label={ACCOUNTS.labels.assigned_user_id} id={record.assigned_user_id} />
);

function Changes({ record, at, schemas }: Props) {
  const member = useMemberNames();
  const industry = useIndustryNames().full;
  const addressType = useTypeNames(ADDRESS_TYPES);
  const country = useCountryName();
  const own = ownWords({ member, industry, country });
  const linked = useTablesOf(ACCOUNTS);
  const words = { schemas, fields: propertiesOf(ACCOUNTS, schemas), linked, own };
  return (
    <History
      kind={ACCOUNTS}
      id={record.id}
      at={at}
      describe={(event) => describe(event, words, { member, addressType, industry, country })}
    />
  );
}

/** What this block puts on its own page, by key on the server. */
const OWN = {
  "accounts.properties": Properties,
  "accounts.addresses": PostalAddresses,
  "accounts.owner": Owner,
  "accounts.history": Changes,
};

/** On the page of an account, which has already read it. */
export const ownWidgets = (props: Props): Record<string, ReactNode> =>
  Object.fromEntries(Object.entries(OWN).map(([key, Widget]) => [key, <Widget key={key} {...props} />]));

/** For the screens that only know which account it is. */
export const supplied: ScreenModule["supplied"] = Object.fromEntries(
  Object.entries(OWN).map(([key, Widget]) => [
    key,
    function Supplied({ id, frozen }: SuppliedProps) {
      const account = useRecord<AccountDetail>(ACCOUNTS, id);
      const schemas = useSchemas();
      const error = account.error ?? schemas.error;
      if (account.data && schemas.data) {
        return <Widget record={account.data} at={null} schemas={schemas.data} frozen={frozen} />;
      }
      if (!error) return <Loading />;
      const retry = () => void Promise.all([account.refetch(), schemas.refetch()]);
      return <LoadFailure error={error} retry={retry} />;
    },
  ]),
);

import type { ComponentType, ReactNode } from "react";
import type { SuppliedProps } from "../../core/module.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useTablesOf } from "../linked/tables.ts";
import { describeCommon } from "../records/changes.ts";
import { History } from "../records/History.tsx";
import { propertiesOf } from "../records/kind.ts";
import { OwnerCard, useMemberNames } from "../records/owner.tsx";
import { useRecord } from "../records/queries.ts";
import { RecordProperties, type RecordProps } from "../records/RecordPage.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { OwnDetail, OwnKind } from "./kind.ts";
import { useKinds } from "./queries.ts";

type Props = RecordProps<OwnDetail> & { kind: OwnKind; frozen: boolean };

const Owner = ({ kind, record }: Props) => (
  <OwnerCard label={kind.labels.assigned_user_id} id={record.assigned_user_id} />
);

function Changes({ kind, record, at, schemas }: Props) {
  const member = useMemberNames();
  const words = {
    schemas,
    fields: propertiesOf(kind, schemas),
    linked: useTablesOf(kind),
    own: ownWords(member),
  };
  return (
    <History
      kind={kind}
      id={record.id}
      at={at}
      describe={(event) => describeCommon(kind, event, words)}
    />
  );
}

/** What is not shown as it is. */
export const ownWords = (member: (id: string) => string) => (key: string, value: unknown) =>
  key === "assigned_user_id" ? member(String(value)) : undefined;

/** The same for all the objects that tenants make, by key on the server. */
const OWN = {
  "records.properties": RecordProperties,
  "records.owner": Owner,
  "records.history": Changes,
};

/** On the page of a record, which has already read it. */
export const ownWidgets = (props: Props): Record<string, ReactNode> =>
  Object.fromEntries(Object.entries(OWN).map(([key, Widget]) => [key, <Widget key={key} {...props} />]));

/** For the screens that only know which record it is. */
export const supplied: Record<string, ComponentType<SuppliedProps>> = Object.fromEntries(
  Object.entries(OWN).map(([key, Widget]) => [
    key,
    function Supplied({ object, id, frozen }: SuppliedProps) {
      const kind = useKinds().data?.find(({ name }) => name === object);
      return kind ? <Read kind={kind} id={id} frozen={frozen} Widget={Widget} /> : null;
    },
  ]),
);

function Read({
  kind,
  id,
  frozen,
  Widget,
}: Pick<Props, "kind" | "frozen"> & { id: string; Widget: ComponentType<Props> }) {
  const record = useRecord<OwnDetail>(kind, id);
  const schemas = useSchemas();
  if (record.data && schemas.data) {
    return (
      <Widget kind={kind} record={record.data} at={null} schemas={schemas.data} frozen={frozen} />
    );
  }
  const error = record.error ?? schemas.error;
  if (!error) return <Loading />;
  const retry = () => void Promise.all([record.refetch(), schemas.refetch()]);
  return <LoadFailure error={error} retry={retry} />;
}

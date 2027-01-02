import type { ComponentType } from "react";
import type { Event } from "../../api/types/Event.ts";
import type { SuppliedProps, ToldProps } from "../../core/module.ts";
import { useTablesOf } from "../linked/tables.ts";
import { describeCommon } from "../records/changes.ts";
import { History } from "../records/History.tsx";
import { propertiesOf } from "../records/kind.ts";
import { OwnerCard, useMemberNames } from "../records/owner.tsx";
import { RecordProperties } from "../records/RecordPage.tsx";
import { drawn, type OwnProps, ReadRecord } from "../records/supplied.tsx";
import { RecordRelations } from "../relations/RecordRelations.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { RecordWorkflows } from "../workflows/RecordWorkflows.tsx";
import type { OwnDetail, OwnKind } from "./kind.ts";
import { useKinds } from "./queries.ts";

type Props = OwnProps<OwnDetail> & { kind: OwnKind };

const Owner = ({ kind, record }: Props) => (
  <OwnerCard label={kind.labels.assigned_user_id} id={record.assigned_user_id} />
);

/** How a line of the history of one of them is told. */
function useTelling(kind: OwnKind, schemas: ExtendedSchema[]) {
  const member = useMemberNames();
  const words = {
    schemas,
    fields: propertiesOf(kind, schemas),
    linked: useTablesOf(kind),
    own: ownWords(member),
    member,
  };
  return (event: Event) => describeCommon(kind, event, words);
}

function Changes({ kind, record, at, schemas }: Props) {
  return <History kind={kind} id={record.id} at={at} describe={useTelling(kind, schemas)} />;
}

/** The same in the history of another record. */
export const toldOf = (kind: OwnKind): ComponentType<ToldProps> =>
  function Told({ event, children }) {
    return children(useTelling(kind, useSchemas().data ?? NONE)(event));
  };
const NONE: ExtendedSchema[] = [];

/** What is not shown as it is. */
export const ownWords = (member: (id: string) => string) => (key: string, value: unknown) =>
  key === "assigned_user_id" ? member(String(value)) : undefined;

/** The same for all the objects that tenants make, by key on the server. */
const OWN = {
  "records.properties": RecordProperties,
  "records.owner": Owner,
  "records.history": Changes,
  "records.relations": RecordRelations,
  "records.workflows": RecordWorkflows,
};

/** On the page of a record, which has already read it. */
export const ownWidgets = (props: Props) => drawn(OWN, props);

/** For the screens that only know which record it is. */
export const supplied: Record<string, ComponentType<SuppliedProps>> = Object.fromEntries(
  Object.entries(OWN).map(([key, Widget]) => [
    key,
    function Supplied({ object, id, frozen }: SuppliedProps) {
      const kind = useKinds().data?.find(({ name }) => name === object);
      if (!kind) return null;
      return (
        <ReadRecord<OwnDetail> kind={kind} id={id}>
          {(props) => <Widget kind={kind} {...props} frozen={frozen} />}
        </ReadRecord>
      );
    },
  ]),
);

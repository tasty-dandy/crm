/** What a module supplies for the pages of its own records: the same on the page and elsewhere. */
import type { ComponentType, ReactNode } from "react";
import type { ScreenModule, SuppliedProps } from "../../core/module.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { AnyRecord, RecordKind } from "./kind.ts";
import { useRecord } from "./queries.ts";
import type { RecordProps } from "./RecordPage.tsx";

export interface OwnProps<Detail> extends RecordProps<Detail> {
  /** Past or archived: nothing can be changed. */
  frozen: boolean;
}

/** By key on the server. */
type Widgets<Props> = Record<string, ComponentType<Props>>;

/** On the page of a record, which has already read it. */
export const drawn = <Props extends object>(
  widgets: Widgets<Props>,
  props: Props,
): Record<string, ReactNode> =>
  Object.fromEntries(
    Object.entries(widgets).map(([key, Widget]) => [key, <Widget key={key} {...props} />]),
  );

/** For a screen that only knows which record it is: reads it. */
export function ReadRecord<Detail extends AnyRecord>({
  kind,
  id,
  children,
}: {
  kind: RecordKind<string>;
  id: string;
  children: (props: RecordProps<Detail>) => ReactNode;
}) {
  const record = useRecord<Detail>(kind, id);
  const schemas = useSchemas();
  if (record.data && schemas.data) {
    return children({ record: record.data, at: null, schemas: schemas.data });
  }
  const error = record.error ?? schemas.error;
  if (!error) return <Loading />;
  const retry = () => void Promise.all([record.refetch(), schemas.refetch()]);
  return <LoadFailure error={error} retry={retry} />;
}

/** The widgets of a type of record, for the screens that only know which one it is. */
export const suppliedBy = <Detail extends AnyRecord>(
  kind: RecordKind<string>,
  widgets: Widgets<OwnProps<Detail>>,
): NonNullable<ScreenModule["supplied"]> =>
  Object.fromEntries(
    Object.entries(widgets).map(([key, Widget]) => [
      key,
      function Supplied({ id, frozen }: SuppliedProps) {
        return (
          <ReadRecord<Detail> kind={kind} id={id}>
            {(props) => <Widget {...props} frozen={frozen} />}
          </ReadRecord>
        );
      },
    ]),
  );

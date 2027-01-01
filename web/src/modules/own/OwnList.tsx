import type { ExtendedOwnRecord } from "../../api/types/ExtendedOwnRecord.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { LoadFailure, Loading, Opener } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { RecordList, type Within } from "../records/RecordList.tsx";
import { FieldText } from "../schemas/FieldText.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { columnsOf, CREATED, type ListColumn, OWNER, shownOf } from "./columns.ts";
import { Origin } from "./Delivered.tsx";
import type { OwnKind } from "./kind.ts";

const ORIGIN = "origin";

/** `chosen`: keys of its columns. With all of them otherwise. */
export function OwnList({
  kind,
  within,
  chosen,
}: {
  kind: OwnKind;
  within?: Within;
  chosen?: string[] | undefined;
}) {
  const { tenant, production, path } = useTenant();
  const schemas = useSchemas();
  const { labels } = kind;
  if (!schemas.data) {
    return schemas.error ? (
      <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
    ) : (
      <Loading />
    );
  }
  const shown = shownOf(columnsOf(kind, schemas.data), chosen);
  const origin = { key: ORIGIN, label: t.reference.origin };
  const properties = shown.filter(({ field }) => field).length;
  // What goes to production, and what does not. What was chosen is as it will be there.
  const columns = production && !chosen ? shown.toSpliced(properties, 0, origin) : shown;
  const texts = t.own;
  const cell = ({ key, label, field }: ListColumn, record: ExtendedOwnRecord) => {
    if (field) {
      const value = record.extended[key];
      return (
        <td key={key} data-label={label}>
          {value !== undefined && value !== null && (
            <FieldText {...{ field, value }} schemas={schemas.data} />
          )}
        </td>
      );
    }
    if (key === ORIGIN) {
      return (
        <td key={key} data-label={label}>
          <Origin record={record} />
        </td>
      );
    }
    if (key === OWNER) {
      return (
        <td key={key}>
          <Owner id={record.assigned_user_id} />
        </td>
      );
    }
    return (
      <td key={key} className="muted" data-label={label}>
        {moment(key === CREATED ? record.created_at : record.updated_at)}
      </td>
    );
  };
  return (
    <RecordList<ExtendedOwnRecord>
      kind={kind}
      wide
      {...(within && { within })}
      notice={
        production && (
          <p className="banner warm">
            <span>
              <strong>{t.modules.testEnvironment(tenant.name)}</strong>
              {t.common.colon}
              {t.reference.stays}
            </span>
          </p>
        )
      }
      filters={{ responsable: "assigned_user_id" }}
      controls={({ value, set }) => (
        <OwnerFilter
          kind={kind}
          label={labels.assigned_user_id}
          value={value("responsable")}
          onChange={(id) => set("responsable", id)}
        />
      )}
      sorts={[
        { value: "name", label: texts.sorts.name },
        { value: "-name", label: texts.sorts.nameBackwards },
        { value: "-created_at", label: texts.sorts.lastCreated },
        { value: "created_at", label: texts.sorts.firstCreated },
        { value: "-updated_at", label: texts.sorts.lastUpdated },
      ]}
      columns={[labels.name, ...columns.map(({ label }) => label)]}
      row={(record) => (
        <>
          <th scope="row">
            <span className="identity">
              <LetterTile name={record.name} color={colorOf(record.name)} />
              <Opener to={path(`${kind.path}/${record.id}`)}>{record.name}</Opener>
            </span>
          </th>
          {columns.map((column) => cell(column, record))}
        </>
      )}
      texts={{ ...texts.list, archived: texts.archivedOf(kind.made!.title) }}
    />
  );
}

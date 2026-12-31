import type { ReactNode } from "react";
import type { ExtendedOwnRecord } from "../../api/types/ExtendedOwnRecord.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading, Opener } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { propertiesOf } from "../records/kind.ts";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { RecordList } from "../records/RecordList.tsx";
import { FieldText } from "../schemas/FieldText.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { activeOnly } from "../schemas/values.ts";
import { Origin } from "./Delivered.tsx";
import type { OwnKind } from "./kind.ts";

/** With all the fields: nobody chooses the columns yet. */
export function OwnList({
  kind,
  title,
  tools,
}: {
  kind: OwnKind;
  /** Of the page of the tenant that has this list, and what can be done with it. */
  title?: string;
  tools?: ReactNode;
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
  const added = activeOnly(propertiesOf(kind, schemas.data));
  const texts = t.own;
  return (
    <RecordList<ExtendedOwnRecord>
      kind={kind}
      wide
      {...(title !== undefined && { title })}
      tools={tools}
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
      columns={[
        labels.name,
        ...added.map((field) => named(field.labels)),
        // What goes to production, and what does not.
        ...(production ? [t.reference.origin] : []),
        labels.assigned_user_id,
        texts.createdAt,
        texts.updatedAt,
      ]}
      row={(record) => (
        <>
          <th scope="row">
            <span className="identity">
              <LetterTile name={record.name} color={colorOf(record.name)} />
              <Opener to={path(`${kind.path}/${record.id}`)}>{record.name}</Opener>
            </span>
          </th>
          {added.map((field) => {
            const value = record.extended[field.key];
            return (
              <td key={field.id} data-label={named(field.labels)}>
                {value !== undefined && value !== null && (
                  <FieldText {...{ field, value }} schemas={schemas.data} />
                )}
              </td>
            );
          })}
          {production && (
            <td data-label={t.reference.origin}>
              <Origin record={record} />
            </td>
          )}
          <td>
            <Owner id={record.assigned_user_id} />
          </td>
          <td className="muted" data-label={texts.createdAt}>
            {moment(record.created_at)}
          </td>
          <td className="muted" data-label={texts.updatedAt}>
            {moment(record.updated_at)}
          </td>
        </>
      )}
      texts={{ ...texts.list, archived: texts.archivedOf(kind.made!.title) }}
    />
  );
}

import type { ExtendedOwnRecord } from "../../api/types/ExtendedOwnRecord.ts";
import type { ListingColumn } from "../../api/types/ListingColumn.ts";
import { useTenant } from "../../core/tenant.ts";
import { culture, languageOf, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading, Opener } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { propertiesOf } from "../records/kind.ts";
import { Owner, OwnerFilter } from "../records/owner.tsx";
import { type Cells, RecordList, type Within } from "../records/RecordList.tsx";
import { FieldText } from "../schemas/FieldText.tsx";
import { FilesCell, RecordImage } from "../schemas/files/Files.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { Origin } from "./Delivered.tsx";
import type { OwnKind } from "./kind.ts";

const ORIGIN = "origin";

/** What goes to production, and what does not: only where the versions are prepared. */
function withOrigin(columns: ListingColumn[]): ListingColumn[] {
  const origin = {
    key: ORIGIN,
    labels: { [languageOf(culture)]: t.reference.origin },
    property: null,
    setting: ORIGIN,
    measured: null,
  };
  const after = columns.findLastIndex(({ property }) => property !== null);
  return columns.toSpliced(Math.max(after, 0) + 1, 0, origin);
}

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
  const { production, path } = useTenant();
  const schemas = useSchemas();
  if (!schemas.data) {
    return schemas.error ? (
      <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
    ) : (
      <Loading />
    );
  }
  const all = propertiesOf(kind, schemas.data);
  const fields = new Map(all.map((field) => [field.key, field]));
  const texts = t.own;
  const time = (label: string, value: string) => (
    <td className="muted" data-label={label}>
      {moment(value)}
    </td>
  );
  const cells: Cells<ExtendedOwnRecord> = {
    name: (record) => (
      <th scope="row">
        <span className="identity">
          <RecordImage fields={all} values={record.extended} schemas={schemas.data}>
            <LetterTile name={record.name} color={colorOf(record.name)} />
          </RecordImage>
          <Opener to={path(`${kind.path}/${record.id}`)}>{record.name}</Opener>
        </span>
      </th>
    ),
    assigned_user_id: (record) => (
      <td>
        <Owner id={record.assigned_user_id} />
      </td>
    ),
  };
  const cell = ({ key, labels, property }: ListingColumn, record: ExtendedOwnRecord) => {
    const label = named(labels);
    if (property !== null) {
      const field = fields.get(property);
      const value = record.extended[property];
      if (field?.type === "file") {
        return (
          <td data-label={label}>
            <FilesCell {...{ field, value }} schemas={schemas.data} />
          </td>
        );
      }
      return (
        <td data-label={label}>
          {field &&
            value !== undefined &&
            value !== null &&
            // Too big for a line: it is drawn on the record.
            (field.format === "mermaid" ? (
              <span className="muted">{t.schemas.diagram}</span>
            ) : (
              <FieldText {...{ field, value }} schemas={schemas.data} />
            ))}
        </td>
      );
    }
    switch (key) {
      case ORIGIN:
        return (
          <td data-label={label}>
            <Origin record={record} />
          </td>
        );
      case "created_at":
        return time(label, record.created_at);
      case "updated_at":
        return time(label, record.updated_at);
      default:
        return cells[key]?.(record);
    }
  };
  return (
    <RecordList<ExtendedOwnRecord>
      kind={kind}
      wide
      {...(within && { within })}
      filters={{
        assigned_user_id: {
          name: "responsable",
          control: (tools) => <OwnerFilter kind={kind} {...tools} />,
        },
      }}
      chosen={chosen}
      // What was chosen is as it will be in production.
      {...(production && !chosen && { arrange: withOrigin })}
      cell={cell}
      texts={{ ...texts.list, archived: texts.archivedOf(kind.made!.title) }}
    />
  );
}

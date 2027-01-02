import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { LinkedRow } from "../../api/types/LinkedRow.ts";
import type { LinkedRowInput } from "../../api/types/LinkedRowInput.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useBlockFields, useBlockTitle } from "../../core/block.ts";
import type { SuppliedProps } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../../ui/controls.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import { useRowActions } from "../records/actions.tsx";
import { AddedInputs, AddedLines, hasWithdrawn, isAboutAdded } from "../records/Added.tsx";
import { rowText } from "../records/changes.ts";
import { fieldsOf, type RecordKind } from "../records/kind.ts";
import { useRecordChange } from "../records/queries.ts";
import { RemoveRow, RowsCard } from "../records/Rows.tsx";
import { RowSpecializationParts, SpecializedLines, useRowSpecializations } from "../records/specializations.tsx";
import { ownObjectOf } from "../schemas/keys.ts";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, valuesOf, withdrawnIn } from "../schemas/values.ts";
import { useTablesOf } from "./tables.ts";

/** What its rows need to know of a type of record. */
type Kind = Pick<RecordKind<string>, "name">;

interface Props extends SuppliedProps {
  table: LinkedTable;
}

/** All those of a record, for a page that places nothing by itself. */
export function LinkedTables({ kind, ...props }: SuppliedProps & { kind: RecordKind<string> }) {
  const rows = useTablesOf(kind).filter((table) => table.kind === "lines");
  return rows.map((table) => (
    <LinkedRows key={table.table} table={table} {...props} />
  ));
}

/** The rows of a table that the tenant linked to an object, in the page of a record. */
export function LinkedRows({ table, object, id, frozen, at }: Props) {
  const { tenant, api, path } = useTenant();
  // The properties and the events of an object that the tenant made have not quite the same name.
  const kind: Kind = { name: ownObjectOf(table.object) };
  const actions = useRowActions({ ...kind, one: object }, id, table.table);
  const schemas = useSchemas();
  const address = `/linked/${table.table}/${id}`;
  const rows = useQuery({
    // Read again with the record.
    queryKey: [tenant.id, kind.name, id, "linked", table.table, at],
    queryFn: () =>
      api<LinkedRow[]>("GET", at ? `${address}?${new URLSearchParams({ at })}` : address),
  });
  const title = named(table.labels);
  const shownTitle = useBlockTitle(title);
  const known = schemas.data;
  const fields = known ? fieldsOf(table.table, known) : [];
  const active = activeOnly(fields);
  /** Of each row. */
  const told = useBlockFields(fields);
  if (!rows.data || !known) {
    const error = rows.error ?? schemas.error;
    const retry = () => void Promise.all([rows.refetch(), schemas.refetch()]);
    return (
      <section className="card stack">
        <h2>{shownTitle}</h2>
        {error ? <LoadFailure error={error} retry={retry} /> : <Loading />}
      </section>
    );
  }
  const texts = t.linked;
  const row = { kind, address, title, table: table.table, schemas: known };
  return (
    <RowsCard<LinkedRow>
      title={title}
      rows={rows.data}
      icon="tree"
      color="teal"
      texts={{
        add: texts.add,
        empty:
          active.length > 0 ? (
            texts.empty
          ) : (
            <>
              {texts.noField}{" "}
              <Link to={path(`objets/${object}/tables/${table.table}`)}>{texts.seeFields}</Link>
            </>
          ),
        removeThis: texts.removeThis,
      }}
      actions={actions}
      frozen={frozen}
      look={({ id, extended, specializations }) => {
        // It is known by its first value, that is not told twice.
        const first = told.find(
          ({ key, type, archived_at }) => !archived_at && type !== "object" && (extended[key] ?? null) !== null,
        );
        const { [first?.key ?? ""]: _, ...rest } = extended;
        // Unless it can be opened or shown, as the name opens the row, or is to be changed.
        const again =
          first &&
          (first.type === "link" ||
            first.masked || withdrawnIn(first, extended[first.key], known).length > 0);
        const others = again ? extended : rest;
        return {
          name: rowText(first ? [first] : [], extended, known),
          toChange: hasWithdrawn(table.table, extended, known),
          below: (
            <>
              <AddedLines target={table.table} values={others} schemas={known} fields={told} row={id} />
              <SpecializedLines all={specializations} schemas={known} />
            </>
          ),
        };
      }}
      form={(action, line, close) => (
        <WithPresets target={table.table} parent={id}>
          {(presets) => (
            <RowForm {...row} record={id} action={action} line={line} presets={line ? [] : presets} onClose={close} />
          )}
        </WithPresets>
      )}
      removal={(action, line, close) => (
        <Remove {...row} action={action} line={line} name={rowText(fields, line.extended, known)} onClose={close} />
      )}
    />
  );
}

interface RowProps {
  action: ScreenAction;
  kind: Kind;
  /** Of the rows, on the server. */
  address: string;
  title: string;
  table: string;
  schemas: ExtendedSchema[];
  onClose: () => void;
}

function RowForm({
  action,
  kind,
  address,
  table,
  schemas,
  line,
  presets,
  onClose,
  record,
}: RowProps & {
  line: LinkedRow | undefined;
  presets: AvailablePreset[];
  /** Id of the one that has the rows. */
  record: string;
}) {
  const { perform } = useTenant();
  const start = useStart({ target: table, schemas, presets, usual: {}, saved: line?.extended });
  const input = { extended: valuesOf(start.properties, start.extended, schemas) };
  const specialized = useRowSpecializations({
    target: table,
    schemas,
    record: { ...input, id: line?.id, record_id: record },
    saved: line?.specializations,
  });
  const save = useRecordChange<void, unknown>(
    kind,
    async () => {
      const body: LinkedRowInput = await specialized.sent(input);
      return line
        ? perform(action, "PUT", `${address}/${line.id}`, body)
        : perform(action, "POST", address, body);
    },
    onClose,
  );
  const texts = t.linked;
  return (
    <Dialog title={named(action.names)} onClose={onClose}>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (save.isPending) return;
          save.mutate();
        }}
      >
        {start.choice}
        <AddedInputs
          bare
          fields={start.properties}
          drafts={start.extended}
          onChange={start.setExtended}
          schemas={schemas}
          error={save.error}
        />
        <RowSpecializationParts of={specialized} refused={save.error} />
        {!isAboutAdded(save.error) && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {texts.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

function Remove({
  action,
  kind,
  address,
  title,
  line,
  name,
  onClose,
}: RowProps & { line: LinkedRow; name: string }) {
  const { perform } = useTenant();
  const remove = useRecordChange<void, unknown>(
    kind,
    () => perform(action, "DELETE", `${address}/${line.id}`),
    onClose,
  );
  return (
    <RemoveRow
      title={t.linked.removing(title)}
      confirm={t.linked.remove}
      remove={{ ...remove, mutate: () => remove.mutate() }}
      onClose={onClose}
    >
      {name}
    </RemoveRow>
  );
}

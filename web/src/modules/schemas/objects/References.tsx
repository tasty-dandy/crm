/** What a module brings with it: the records of its objects that are typed with it. */
import { useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { Link } from "react-router";
import type { Field } from "../../../api/types/Field.ts";
import type { OwnObject } from "../../../api/types/OwnObject.ts";
import type { ReferenceRecord } from "../../../api/types/ReferenceRecord.ts";
import type { ReferenceRecordInput } from "../../../api/types/ReferenceRecordInput.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { number } from "../../../i18n/words.ts";
import type { Property } from "../../../property-grid/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Opener,
  SaveButton,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { keepTyped, useTyped } from "../../../ui/typing.ts";
import { ExtendedInput } from "../ExtendedInput.tsx";
import { ownObjectName, ownTableName } from "../keys.ts";
import { useLinkedTables, useOwnObjects, useSchemaChange, useSchemas } from "../queries.ts";
import type { ExtendedSchema } from "../schema.ts";
import { fieldsOf } from "../../records/kind.ts";
import { activeFields, activeOnly, type DraftObject, draftsOf, valuesOf, valueText } from "../values.ts";
import { useArrivals } from "./FieldGrid.tsx";
import { errorsOf, Grid, OtherError } from "./Grid.tsx";
import { READ_ONLY } from "./ListGrid.tsx";
import { useModuleLock } from "./ModuleGrid.tsx";
import { pathTo } from "./place.ts";
import { referencesOf, useModuleActions, useReferences } from "./queries.ts";
import { type DraftRow, isInRow, ReferenceRows, rowsDraft } from "./ReferenceRows.tsx";
import { DeliveredLink, ofReference } from "./DeliveredLink.tsx";
import { LinkSource } from "../LinkInput.tsx";
import { EXTENDED, propertyOf, typedAs, valueIn } from "./referenceFields.ts";
import { useObject } from "./scope.ts";

const REFERENCES = { kind: "references" } as const;

/** Above the middle of the page: how an object is made, and what comes with it. */
export function Tabs({ object, inReference }: { object: OwnObject; inReference: boolean }) {
  const { path } = useTenant();
  const { data } = useReferences(object);
  const name = ownObjectName(object);
  const count = data ? ` (${number(data.length)})` : "";
  return (
    <nav className="tabs objects-tabs" aria-label={named(object.labels)}>
      <Link to={path(pathTo(name))} aria-current={inReference ? undefined : "page"}>
        {t.reference.structure}
      </Link>
      <Link to={path(pathTo(name, REFERENCES))} aria-current={inReference ? "page" : undefined}>
        {t.reference.title}
        {count}
      </Link>
    </nav>
  );
}

function useFields(object: OwnObject) {
  const schemas = useSchemas().data ?? [];
  const schema = schemas.find(
    ({ target, archived_at }) => target === ownTableName(object) && !archived_at,
  );
  return { schemas, fields: ofReference(activeFields(schema)) };
}

interface TableOf {
  /** Its name on the server, and its key among those of the object. */
  table: string;
  key: string;
  name: string;
  fields: Field[];
}

/** The tables linked to the object, with their fields. */
function useTables(object: OwnObject, schemas: ExtendedSchema[]): TableOf[] {
  const linked = useLinkedTables().data ?? [];
  return linked
    .filter((one) => one.kind === "lines" && one.object === ownTableName(object))
    .map(({ table, key, labels }) => ({
      table,
      key,
      name: named(labels),
      fields: ofReference(activeOnly(fieldsOf(table, schemas))),
    }));
}

/** All of them, in place of the diagram. */
export function References({ object, selected }: { object: OwnObject; selected: string | null }) {
  const { path } = useTenant();
  const { arrival } = useObject();
  const { data, error, refetch } = useReferences(object);
  const { schemas, fields } = useFields(object);
  const tables = useTables(object, schemas);
  const lock = useModuleLock(t.reference.elsewhere);
  const texts = t.reference;
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  const name = ownObjectName(object);
  const add = !lock && (
    <LinkButton to={path(pathTo(name, { kind: "newReference" }))}>{`＋ ${texts.add}`}</LinkButton>
  );
  // The grid tells it when there is one.
  const notice = selected === null && arrival.notice;
  return (
    <div className="objects-data stack">
      <output>{notice && <span className="banner good">{notice}</span>}</output>
      {data.length === 0 ? (
        <div className="card centered">
          <p>{texts.empty}</p>
          {add}
        </div>
      ) : (
        <>
          <p className="muted">{texts.intro}</p>
          <section
            className="card table-card scroll"
            // Goes through its columns with the arrows of the keyboard.
            aria-label={texts.title}
            // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <th scope="col">{t.common.name}</th>
                  {fields.map((field) => (
                    <th key={field.id} scope="col">
                      {named(field.labels)}
                    </th>
                  ))}
                  {tables.map(({ key, name }) => (
                    <th key={key} scope="col">
                      {name}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {data.map((one) => (
                  <tr key={one.id} className={one.id === selected ? "opens chosen-line" : "opens"}>
                    <th scope="row">
                      <Opener to={path(pathTo(name, { kind: "reference", reference: one.id }))}>
                        {one.name}
                      </Opener>
                    </th>
                    {fields.map((field) => {
                      const value = one.extended[field.key];
                      return (
                        <td key={field.id} data-label={named(field.labels)}>
                          {value !== undefined && value !== null && valueText(field, value, schemas)}
                        </td>
                      );
                    })}
                    {tables.map(({ key, name }) => (
                      <td key={key} data-label={name}>
                        {t.linked.rows(one.linked[key]?.length ?? 0)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
          {add && <div>{add}</div>}
        </>
      )}
    </div>
  );
}

/** One of them in the grid, or another one to add. */
export function ReferenceOf({ id }: { id: string | null }) {
  const { scope } = useObject();
  const object = useOwnObjects().data?.find((one) => ownTableName(one) === scope.main.key);
  return object ? <Loaded object={object} id={id} /> : <UnknownPage />;
}

function Loaded({ object, id }: { object: OwnObject; id: string | null }) {
  const { data, error, refetch } = useReferences(object);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  const one = data.find((one) => one.id === id) ?? null;
  // Removed by someone else, or an address of long ago.
  return one || id === null ? <ReferenceGrid object={object} one={one} /> : <UnknownPage />;
}

interface Draft {
  name: string;
  extended: DraftObject;
  /** By key of the table. */
  linked: Record<string, DraftRow[]>;
}

/** The rows that were just saved, under the keys that they have here. */
const withOwnKeys = (sent: Draft, saved: Draft): Draft => ({
  ...saved,
  linked: Object.fromEntries(
    Object.entries(saved.linked).map(([table, rows]) => [
      table,
      rows.map((row, rank) => ({ ...row, key: sent.linked[table]?.[rank]?.key ?? row.key })),
    ]),
  ),
});

const LINKED = "linked.";

function ReferenceGrid({ object, one }: { object: OwnObject; one: ReferenceRecord | null }) {
  const { tenant, path, perform } = useTenant();
  const { arrival, scope } = useObject();
  const actions = useModuleActions(scope.main.block).data;
  const told = one ? actions?.reference : actions?.tables[scope.main.key];
  const saving = told?.find(({ key }) => key === (one ? "update" : "add_reference"));
  const withdrawing = actions?.reference.find(({ key }) => key === "withdraw");
  const queryClient = useQueryClient();
  const { schemas, fields } = useFields(object);
  const tables = useTables(object, schemas);
  const lock = useModuleLock(t.reference.elsewhere);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [removing, setRemoving] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const draftOf = (one: ReferenceRecord | null): Draft => ({
    name: one?.name ?? "",
    extended: draftsOf(fields, one?.extended ?? {}, schemas),
    linked: Object.fromEntries(
      tables.map(({ key, fields }) => [key, rowsDraft(one?.linked[key] ?? [], fields, schemas)]),
    ),
  });
  const { typed, draft, setTyped, sends, keeps } = useTyped(draftOf(one));
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const goTo = useArrivals(leaving.leave);
  const texts = t.reference;
  const name = ownObjectName(object);
  const address = referencesOf(object);
  // The records follow at once.
  const refresh = () => void queryClient.invalidateQueries({ queryKey: [tenant.id, name] });
  const save = useSchemaChange(
    async (entered: Draft) => {
      sends(entered);
      const { name, extended, linked } = entered;
      const input: ReferenceRecordInput = {
        name,
        extended: valuesOf(fields, extended, schemas),
        linked: Object.fromEntries(
          tables.map(({ key, fields }) => [
            key,
            (linked[key] ?? []).map(({ id, extended }) => ({
              id,
              extended: valuesOf(fields, extended, schemas),
            })),
          ]),
        ),
      };
      return one
        ? perform<ReferenceRecord>(saving!, "PUT", `${address}/${one.id}`, input)
        : perform<ReferenceRecord>(saving!, "POST", address, input);
    },
    (saved) => {
      refresh();
      if (one) {
        // The server gives an id to the new rows: they are not added again.
        const all = keeps((sent, now) => keepTyped(sent, withOwnKeys(sent, draftOf(saved)), now));
        setDone(all ? t.objects.saved : null);
      } else {
        leaving.release();
        goTo(pathTo(name, { kind: "reference", reference: saved.id }), { notice: texts.added });
      }
    },
  );
  const readAgain = () => queryClient.invalidateQueries({ queryKey: [tenant.id, "schemas"] });
  const remove = useAction({
    mutationFn: () => perform<void>(withdrawing!, "DELETE", `${address}/${one!.id}`),
    onSuccess: () => {
      // First: once they are read again, it has no page any more.
      leaving.release();
      goTo(pathTo(name, REFERENCES), { notice: texts.removed(one!.name) });
      refresh();
      return readAgain();
    },
    onError: () => void readAgain(),
  });
  const change = (next: Partial<Draft>) => {
    setTyped({ ...draft, ...next });
    setDone(null);
  };
  const properties: Property[] = [
    { key: "name", label: t.common.name, group: "general", type: "text", required: true, readOnly: lock !== null },
    ...fields.map((field): Property => {
      const key = EXTENDED + field.key;
      if (lock) return { ...READ_ONLY, key, label: named(field.labels), group: "fields" };
      return (
        propertyOf(field, draft.extended[field.key], schemas) ?? {
          key,
          label: named(field.labels),
          group: "fields",
          type: "custom",
          render: (control) => (
            <div id={control.id} className="objects-several">
              <ExtendedInput
                fields={[field]}
                drafts={draft.extended}
                onChange={(extended) => change({ extended })}
                schemas={schemas}
                // Told under the property when it is about all of it.
                error={errorsOf(save.error, [{ key } as Property])[key] ? null : save.error}
                path="extended"
              />
            </div>
          ),
        }
      );
    }),
    ...tables.map(({ key, name, fields }): Property => ({
      key: LINKED + key,
      label: name,
      group: "tables",
      type: "custom",
      render: (control) => (
        <ReferenceRows
          id={control.id}
          name={name}
          fields={fields}
          schemas={schemas}
          rows={draft.linked[key] ?? []}
          {...(lock === null && {
            onChange: (rows: DraftRow[]) =>
              change({ linked: { ...draft.linked, [key]: rows } }),
          })}
          error={save.error}
          path={LINKED + key}
        />
      ),
    })),
  ];
  const values = Object.fromEntries(
    fields.map((field) => {
      const saved = one?.extended[field.key];
      const value = lock
        ? saved === undefined || saved === null
          ? null
          : valueText(field, saved, schemas)
        : valueIn(field, draft.extended[field.key]);
      return [EXTENDED + field.key, value];
    }),
  );
  return (
    <LinkSource value={DeliveredLink}>
      <Grid
        form={toSave}
        subject={`${one?.id ?? "new"}${lock ? " locked" : ""}`}
        kind={texts.one}
        title={one?.name ?? texts.add}
        lock={lock?.why}
        done={done}
        groups={[
          { key: "general", label: t.objects.general },
          ...(fields.length > 0 ? [{ key: "fields", label: t.objects.fields }] : []),
          ...(tables.length > 0 ? [{ key: "tables", label: t.linked.tables }] : []),
        ]}
        properties={properties}
        values={{ name: draft.name, ...values }}
        onChange={(key, value) => {
          if (key === "name") change({ name: String(value ?? "") });
          const field = fields.find((one) => EXTENDED + one.key === key);
          if (field) {
            change({ extended: { ...draft.extended, [field.key]: typedAs(value) } });
          }
        }}
        errors={errorsOf(save.error, properties)}
        {...(!lock && { onSubmit: () => saving && !save.isPending && save.mutate(draft) })}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              {/* What is refused in a row is told in it. */}
              {!isInRow(save.error) && <OtherError error={save.error} properties={properties} />}
              {one ? (
                <SaveButton changed={typed !== null} busy={save.isPending} />
              ) : (
                <Button type="submit" primary busy={save.isPending}>
                  {t.common.add}
                </Button>
              )}
              {one ? (
                withdrawing && <Button onClick={() => setRemoving(true)}>{texts.remove}</Button>
              ) : (
                <LinkButton to={path(pathTo(name, REFERENCES))}>{t.common.cancel}</LinkButton>
              )}
            </>
          )
        }
      />
      {removing && (
        <Dialog title={texts.removeTitle(one!.name)} onClose={() => setRemoving(false)}>
          <p>{texts.removeHelp}</p>
          <ErrorNote error={remove.error} />
          <div className="row">
            <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
              {texts.remove}
            </Button>
            <Button onClick={() => setRemoving(false)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {leaving.dialog}
    </LinkSource>
  );
}

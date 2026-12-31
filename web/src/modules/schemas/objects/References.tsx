/** What a module brings with it: the records of its objects that are typed with it. */
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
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
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { ExtendedInput } from "../ExtendedInput.tsx";
import { ownObjectName, ownTableName } from "../keys.ts";
import { useOwnObjects, useSchemaChange, useSchemas } from "../queries.ts";
import { activeFields, type DraftObject, draftsOf, valuesOf, valueText } from "../values.ts";
import { useArrivals } from "./FieldGrid.tsx";
import { errorsOf, Grid, OtherError } from "./Grid.tsx";
import { READ_ONLY } from "./ListGrid.tsx";
import { useModuleLock } from "./ModuleGrid.tsx";
import { pathTo } from "./place.ts";
import { referencesOf, useReferences } from "./queries.ts";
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
  return { schemas, fields: activeFields(schema) };
}

/** All of them, in place of the diagram. */
export function References({ object, selected }: { object: OwnObject; selected: string | null }) {
  const { path } = useTenant();
  const { arrival } = useObject();
  const { data, error, refetch } = useReferences(object);
  const { schemas, fields } = useFields(object);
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
}

function ReferenceGrid({ object, one }: { object: OwnObject; one: ReferenceRecord | null }) {
  const { tenant, path, api } = useTenant();
  const { arrival } = useObject();
  const queryClient = useQueryClient();
  const { schemas, fields } = useFields(object);
  const lock = useModuleLock(t.reference.elsewhere);
  const [typed, setTyped] = useState<Draft | null>(null);
  const [done, setDone] = useState(arrival.notice ?? null);
  const [removing, setRemoving] = useState(false);
  const leaving = useUnsavedChanges(typed !== null);
  const goTo = useArrivals(leaving.leave);
  const texts = t.reference;
  const name = ownObjectName(object);
  const address = referencesOf(object);
  const draft = typed ?? {
    name: one?.name ?? "",
    extended: draftsOf(fields, one?.extended ?? {}, schemas),
  };
  // The records follow at once.
  const refresh = () => void queryClient.invalidateQueries({ queryKey: [tenant.id, name] });
  const save = useSchemaChange(
    async ({ name, extended }: Draft) => {
      const input: ReferenceRecordInput = { name, extended: valuesOf(fields, extended, schemas) };
      return one
        ? api<ReferenceRecord>("PUT", `${address}/${one.id}`, input)
        : api<ReferenceRecord>("POST", address, input);
    },
    (saved) => {
      refresh();
      if (one) {
        setTyped(null);
        setDone(t.objects.saved);
      } else {
        leaving.release();
        goTo(pathTo(name, { kind: "reference", reference: saved.id }), { notice: texts.added });
      }
    },
  );
  const readAgain = () => queryClient.invalidateQueries({ queryKey: [tenant.id, "schemas"] });
  const remove = useAction({
    mutationFn: () => api<void>("DELETE", `${address}/${one!.id}`),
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
    <>
      <Grid
        subject={`${one?.id ?? "new"}${lock ? " locked" : ""}`}
        kind={texts.one}
        title={one?.name ?? texts.add}
        lock={lock?.why}
        done={done}
        groups={[
          { key: "general", label: t.objects.general },
          ...(fields.length > 0 ? [{ key: "fields", label: t.objects.fields }] : []),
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
        {...(!lock && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              <Button type="submit" primary busy={save.isPending}>
                {one ? t.common.save : t.common.add}
              </Button>
              {one ? (
                <Button onClick={() => setRemoving(true)}>{texts.remove}</Button>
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
    </>
  );
}

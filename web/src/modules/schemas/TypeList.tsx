import { useState } from "react";
import type { Labels } from "../../api/types/Labels.ts";
import type { RecordType } from "../../api/types/RecordType.ts";
import { isAboutNames, NameInputs } from "../../core/NameInputs.tsx";
import { useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { type TypeListKind, urlOf, useTypeChange, useTypes } from "./typeLists.ts";

/** A list of types that records use, changed by administrators. */
export function TypeList({ list }: { list: TypeListKind }) {
  const { can } = useTenant();
  return can(`${list.record}.read`) ? <Section list={list} /> : null;
}

function Section({ list }: { list: TypeListKind }) {
  const types = useTypes(list);
  return (
    <section className="card stack form" aria-labelledby={list.path}>
      <h2 id={list.path}>{list.texts.title}</h2>
      <p className="muted">{list.texts.help}</p>
      {types.data ? (
        <Types list={list} types={types.data} />
      ) : types.error ? (
        <LoadFailure error={types.error} retry={() => void types.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

function Types({ list, types }: { list: TypeListKind; types: RecordType[] }) {
  const { tenant, api } = useTenant();
  const [open, setOpen] = useState<{ type: RecordType; deleting: boolean } | null>(null);
  const change = useTypeChange(list, (type: RecordType & { to: "archive" | "restore" }) =>
    api("POST", `${urlOf(list)}/${type.id}/${type.to}`),
  );
  const reorder = useTypeChange(list, (ids: string[]) =>
    api("PUT", `${urlOf(list)}/order`, { types: ids }),
  );
  const settingsLocked = useSettingsLock();
  const locked = !tenant.is_admin || settingsLocked;
  const active = types.filter((type) => !type.archived_at);
  const archived = types.filter((type) => type.archived_at);
  const last = active.length === 1;

  function move(index: number, by: 1 | -1) {
    const ids = active.map((type) => type.id);
    const [moved] = ids.splice(index, 1);
    ids.splice(index + by, 0, moved!);
    change.reset();
    reorder.mutate(ids);
  }
  function setArchived(type: RecordType, to: "archive" | "restore") {
    reorder.reset();
    change.mutate({ ...type, to });
  }
  const deleteButton = (type: RecordType, idle = false) => (
    <Button
      aria-label={t.common.deleteThis(named(type.labels))}
      locked={locked}
      idle={idle}
      onClick={() => setOpen({ type, deleting: true })}
    >
      {t.common.delete}
    </Button>
  );

  return (
    <>
      <ErrorNote error={reorder.error ?? change.error} />
      <ul className="stack tight">
        {active.map((type, index) => (
          <li key={type.id} className="row apart">
            <strong>{named(type.labels)}</strong>
            <span className="actions">
              <Button
                writes
                className="square"
                aria-label={t.common.moveUp(named(type.labels))}
                locked={locked}
                idle={index === 0}
                busy={reorder.isPending}
                onClick={() => move(index, -1)}
              >
                <Icon name="arrowUp" />
              </Button>
              <Button
                writes
                className="square"
                aria-label={t.common.moveDown(named(type.labels))}
                locked={locked}
                idle={index === active.length - 1}
                busy={reorder.isPending}
                onClick={() => move(index, 1)}
              >
                <Icon name="arrowDown" />
              </Button>
              <Button
                writes
                aria-label={t.common.editThis(named(type.labels))}
                locked={locked}
                onClick={() => setOpen({ type, deleting: false })}
              >
                {t.common.edit}
              </Button>
              {type.used ? (
                <Button
                  writes
                  aria-label={t.common.archiveThis(named(type.labels))}
                  locked={locked}
                  idle={last}
                  busy={change.isPending}
                  onClick={() => setArchived(type, "archive")}
                >
                  {t.common.archive}
                </Button>
              ) : (
                deleteButton(type, last)
              )}
            </span>
          </li>
        ))}
      </ul>
      {last && <p className="help">{t.schemas.keepOneType}</p>}
      <AddType list={list} />
      {archived.length > 0 && (
        <>
          <h3>{t.schemas.archivedTypes}</h3>
          <p className="muted">{t.schemas.archivedTypesHelp}</p>
          <ul className="stack tight">
            {archived.map((type) => (
              <li key={type.id} className="row apart">
                <span>{named(type.labels)}</span>
                <span className="actions">
                  <Button
                    writes
                    aria-label={t.common.restoreThis(named(type.labels))}
                    locked={locked}
                    busy={change.isPending}
                    onClick={() => setArchived(type, "restore")}
                  >
                    {t.common.restore}
                  </Button>
                  {!type.used && deleteButton(type)}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
      {open &&
        (open.deleting ? (
          <DeleteType list={list} type={open.type} onClose={() => setOpen(null)} />
        ) : (
          <RenameType list={list} type={open.type} onClose={() => setOpen(null)} />
        ))}
    </>
  );
}

function AddType({ list }: { list: TypeListKind }) {
  const { tenant, api } = useTenant();
  const [labels, setLabels] = useState<Labels>({});
  const settingsLocked = useSettingsLock();
  const locked = !tenant.is_admin || settingsLocked;
  const add = useTypeChange(list, 
    () => api("POST", urlOf(list), { labels }),
    () => setLabels({}),
  );
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!locked && !add.isPending) add.mutate(undefined);
      }}
    >
      <NameInputs
        label={t.schemas.newType}
        placeholder={list.texts.example}
        readOnly={locked}
        value={labels}
        onChange={setLabels}
        error={add.error}
      />
      {!isAboutNames(add.error, tenant) && <ErrorNote error={add.error} />}
      <div className="row">
        <Button type="submit" locked={locked} busy={add.isPending}>
          {t.schemas.addType}
        </Button>
      </div>
    </form>
  );
}

interface DialogProps {
  list: TypeListKind;
  type: RecordType;
  onClose: () => void;
}

function RenameType({ list, type, onClose }: DialogProps) {
  const { tenant, api } = useTenant();
  const [labels, setLabels] = useState(type.labels);
  const save = useTypeChange(list, () => api("PUT", `${urlOf(list)}/${type.id}`, { labels }), onClose);
  return (
    <Dialog title={t.common.editing(named(type.labels))} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate(undefined);
        }}
      >
        <NameInputs
          help={t.schemas.typeNameHelp}
          value={labels}
          onChange={setLabels}
          error={save.error}
        />
        {!isAboutNames(save.error, tenant) && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

function DeleteType({ list, type, onClose }: DialogProps) {
  const { api } = useTenant();
  const remove = useTypeChange(list, () => api("DELETE", `${urlOf(list)}/${type.id}`), onClose);
  return (
    <Dialog title={t.common.deleting(named(type.labels))} onClose={onClose}>
      <p>
        {t.schemas.unusedType} {t.common.noWayBack}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {t.schemas.deleteType}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

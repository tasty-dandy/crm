import { useState } from "react";
import { Link, useNavigate } from "react-router";
import type { Field } from "../../api/types/Field.ts";
import type { FieldInput } from "../../api/types/FieldInput.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { FieldUpdate } from "../../api/types/FieldUpdate.ts";
import type { Schema } from "../../api/types/Schema.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import {
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  LockNote,
  Select,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { keyFor } from "./keys.ts";
import { groupPath, useSchemaChange } from "./queries.ts";
import { TYPES, typeOptions, typeText } from "./types.ts";
import { activeFields } from "./values.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { isAboutNames, languagesOf, NameInputs } from "../../core/NameInputs.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { choicesOf, filledRows, rowsOf } from "./choices.ts";
import { ChoicesInput } from "./ChoicesInput.tsx";

export const WRITE = "schemas.write";

/** Explains why the buttons are greyed. */
export function SchemaLockNote() {
  const { tenant, can } = useTenant();
  if (can(WRITE)) return <SettingsLockNote />;
  return (
    <LockNote title={t.common.readOnly}>
      {t.common.askAccess(t.schemas.toEdit, tenant.name)}
    </LockNote>
  );
}

interface TableProps {
  schema: SchemaDetail | undefined;
  schemas: SchemaDetail[];
}

/** The properties of a schema: their order, their settings. */
export function FieldTable({ schema, schemas, used }: TableProps & { used: string[] }) {
  const { api, can, path } = useTenant();
  const [deleting, setDeleting] = useState<Field | null>(null);
  const [editing, setEditing] = useState<Field | null>(null);
  const reorder = useSchemaChange((fields: string[]) =>
    api("PUT", `/schemas/${schema!.id}/order`, { fields }),
  );
  const restore = useSchemaChange((field: Field) =>
    api("POST", `/schemas/${field.schema_id}/fields/${field.id}/restore`),
  );
  const archive = useSchemaChange((field: Field) =>
    api("POST", `/schemas/${field.schema_id}/fields/${field.id}/archive`),
  );
  const settingsLocked = useSettingsLock();
  const locked = !can(WRITE) || settingsLocked;
  const fields = activeFields(schema);
  const archived = schema?.fields.filter((field) => field.archived_at) ?? [];

  function move(index: number, by: 1 | -1) {
    const ids = fields.map((field) => field.id);
    const [moved] = ids.splice(index, 1);
    ids.splice(index + by, 0, moved!);
    reorder.mutate(ids);
  }

  return (
    <>
      <ErrorNote error={reorder.error ?? restore.error ?? archive.error} />
      {fields.length === 0 ? (
        <div className="card centered">
          <h2>{t.schemas.none}</h2>
          <p className="muted">{t.schemas.noneHelp}</p>
        </div>
      ) : (
        <div className="card table-card field-table">
          <div className="scroll">
            <table>
              <thead>
                <tr>
                  <th scope="col">{t.common.name}</th>
                  <th scope="col">{t.common.type}</th>
                  <th scope="col">{t.schemas.actions}</th>
                </tr>
              </thead>
              <tbody>
                {fields.map((field, index) => (
                  <tr key={field.id}>
                    <th scope="row">
                      <span className="owner">
                        <span aria-hidden="true" className={`tile text ${TYPES[field.type].color}`}>
                          {TYPES[field.type].sign}
                        </span>
                        <strong>{named(field.labels)}</strong>
                      </span>
                    </th>
                    <td>
                      {typeText(field, schemas)}
                      {field.required && t.schemas.andRequired}
                      {field.type === "object" && (
                        <>
                          {" "}
                          <Link to={path(groupPath(field.id))} aria-label={t.schemas.fieldsOf(named(field.labels))}>
                            {t.schemas.chooseFields}
                          </Link>
                        </>
                      )}
                    </td>
                    <td>
                      <span className="actions">
                        <Button
                          writes
                          className="square"
                          aria-label={t.common.moveUp(named(field.labels))}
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
                          aria-label={t.common.moveDown(named(field.labels))}
                          locked={locked}
                          idle={index === fields.length - 1}
                          busy={reorder.isPending}
                          onClick={() => move(index, 1)}
                        >
                          <Icon name="arrowDown" />
                        </Button>
                        <Button
                          writes
                          aria-label={t.common.editThis(named(field.labels))}
                          locked={locked}
                          onClick={() => setEditing(field)}
                        >
                          {t.common.edit}
                        </Button>
                        {used.includes(field.id) ? (
                          <Button
                            writes
                            aria-label={t.common.archiveThis(named(field.labels))}
                            locked={locked}
                            busy={archive.isPending}
                            onClick={() => archive.mutate(field)}
                          >
                            {t.common.archive}
                          </Button>
                        ) : (
                          <Button
                            aria-label={t.common.deleteThis(named(field.labels))}
                            locked={locked}
                            onClick={() => setDeleting(field)}
                          >
                            {t.common.delete}
                          </Button>
                        )}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
      {archived.length > 0 && (
        <section className="card stack">
          <h2>{t.schemas.archived}</h2>
          <p className="muted">{t.schemas.archivedHelp}</p>
          <ul className="stack tight">
            {archived.map((field) => (
              <li key={field.id} className="row apart">
                <span>
                  <strong>{named(field.labels)}</strong>
                  {t.common.colon}
                  {typeText(field, schemas)}
                </span>
                <span className="actions">
                  <Button
                    writes
                    aria-label={t.common.restoreThis(named(field.labels))}
                    locked={locked}
                    busy={restore.isPending}
                    onClick={() => restore.mutate(field)}
                  >
                    {t.common.restore}
                  </Button>
                  {!used.includes(field.id) && (
                    <Button
                      aria-label={t.common.deleteThis(named(field.labels))}
                      locked={locked}
                      onClick={() => setDeleting(field)}
                    >
                      {t.common.delete}
                    </Button>
                  )}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {editing && (
        <EditField field={editing} schemas={schemas} onClose={() => setEditing(null)} />
      )}
      {deleting && <DeleteField field={deleting} onClose={() => setDeleting(null)} />}
    </>
  );
}

function DeleteField({ field, onClose }: { field: Field; onClose: () => void }) {
  const { api } = useTenant();
  const remove = useSchemaChange(
    () => api("DELETE", `/schemas/${field.schema_id}/fields/${field.id}`),
    onClose,
  );
  return (
    <Dialog title={t.common.deleting(named(field.labels))} onClose={onClose}>
      <p>
        {t.schemas.unused}{" "}
        {field.type === "object" && `${t.schemas.groupDeletedToo} `}
        {t.common.noWayBack}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {t.schemas.deleteProperty}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

function EditField({
  field,
  schemas,
  onClose,
}: {
  field: Field;
  schemas: SchemaDetail[];
  onClose: () => void;
}) {
  const { tenant, api } = useTenant();
  const path = `/schemas/${field.schema_id}/fields/${field.id}`;
  const [labels, setLabels] = useState(field.labels);
  const [required, setRequired] = useState(field.required);
  const [choices, setChoices] = useState(() => rowsOf(field.options));
  const save = useSchemaChange((input: FieldUpdate) => api("PUT", path, input), onClose);
  const busy = save.isPending;
  return (
    <Dialog title={t.common.editing(named(field.labels))} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (busy) return;
          const rows = field.type === "choice" ? filledRows(choices) : [];
          setChoices(rows);
          save.mutate({
            labels,
            required,
            options: choicesOf(rows, languagesOf(tenant)[0]),
            position: field.position,
          });
        }}
      >
        <NameInputs value={labels} onChange={setLabels} error={save.error} />
        <p className="muted">{t.schemas.typeIsFixed(typeText(field, schemas))}</p>
        {field.type === "choice" && (
          <ChoicesInput rows={choices} onChange={setChoices} error={save.error} />
        )}
        <Checkbox label={t.common.required} checked={required} onChange={setRequired} />
        {!isAboutNames(save.error, tenant) && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={busy}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

interface AddProps {
  schema: SchemaDetail | undefined;
  /** Creates the schema when its first property is added. */
  create?: () => Promise<Schema>;
}

export function AddField({ schema, create }: AddProps) {
  const { tenant, api, can, path } = useTenant();
  const settingsLocked = useSettingsLock();
  const locked = !can(WRITE) || settingsLocked;
  const reference = languagesOf(tenant)[0];
  const navigate = useNavigate();
  const [labels, setLabels] = useState<Labels>({});
  const [type, setType] = useState<FieldType>("text");
  const [choices, setChoices] = useState(() => rowsOf([]));
  const [multiple, setMultiple] = useState(false);
  const [required, setRequired] = useState(false);
  const add = useSchemaChange(
    async (input: FieldInput) => {
      const id = schema?.id ?? (await create!()).id;
      return api<Field>("POST", `/schemas/${id}/fields`, input);
    },
    (field) => {
      if (field.type === "object") {
        void navigate(path(groupPath(field.id)));
        return;
      }
      setLabels({});
      setChoices(rowsOf([]));
      setMultiple(false);
      setRequired(false);
    },
  );
  return (
    <form
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (add.isPending || locked) return;
        const rows = type === "choice" ? filledRows(choices) : [];
        if (type === "choice") setChoices(rows);
        add.mutate({
          key: keyFor(labels[reference] ?? "", schema?.fields.map((field) => field.key) ?? []),
          labels,
          type,
          multiple,
          required,
          options: choicesOf(rows, reference),
          nested_schema_id: null,
          position: null,
        });
      }}
    >
      <h2>{t.schemas.add}</h2>
      <NameInputs
        placeholder={t.schemas.example}
        value={labels}
        onChange={setLabels}
        error={add.error}
      />
      <Select
        label={t.common.type}
        help={t.schemas.typeHelp}
        value={type}
        onChange={(value) => setType(value as FieldType)}
        options={typeOptions()}
      />
      {type === "choice" && (
        <ChoicesInput rows={choices} onChange={setChoices} error={add.error} />
      )}
      {type === "object" && (
        <p className="help">{t.schemas.groupExample}</p>
      )}
      <Checkbox
        label={type === "object" ? t.schemas.repeatable : t.schemas.several}
        checked={multiple}
        onChange={setMultiple}
      />
      <Checkbox label={t.common.required} checked={required} onChange={setRequired} />
      {!isAboutNames(add.error, tenant) && <ErrorNote error={add.error} />}
      <Button type="submit" primary locked={locked} busy={add.isPending}>
        {t.schemas.addThis}
      </Button>
    </form>
  );
}

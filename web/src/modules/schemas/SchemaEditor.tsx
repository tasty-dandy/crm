import { useState } from "react";
import { Link, useNavigate } from "react-router";
import type { Field } from "../../api/types/Field.ts";
import type { FieldInput } from "../../api/types/FieldInput.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { FieldUpdate } from "../../api/types/FieldUpdate.ts";
import type { Schema } from "../../api/types/Schema.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  Labeled,
  LockNote,
  problemOf,
  Select,
  TextInput,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { keyFor } from "./keys.ts";
import { groupPath, useSchemaChange } from "./queries.ts";
import { choicesOf, TYPES, typeText } from "./types.ts";
import { activeFields } from "./values.ts";

export const WRITE = "schemas.write";

/** Explains why the buttons are greyed. */
export function SchemaLockNote() {
  const { tenant, can } = useTenant();
  if (can(WRITE)) return null;
  return (
    <LockNote title="Lecture seule.">
      Pour modifier les propriétés, demandez l'accès à un administrateur de {tenant.name}.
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
  const locked = !can(WRITE);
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
          <h2>Aucune propriété pour l'instant</h2>
          <p className="muted">Ajoutez la première : un nom et un type suffisent.</p>
        </div>
      ) : (
        <div className="card table-card field-table">
          <div className="scroll">
            <table>
              <thead>
                <tr>
                  <th scope="col">Nom</th>
                  <th scope="col">Type</th>
                  <th scope="col">Actions</th>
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
                        <strong>{field.label}</strong>
                      </span>
                    </th>
                    <td>
                      {typeText(field, schemas)}
                      {field.required && ", obligatoire"}
                      {field.type === "object" && (
                        <>
                          {" "}
                          <Link to={path(groupPath(field.id))} aria-label={`Champs de ${field.label}`}>
                            Choisir ses champs
                          </Link>
                        </>
                      )}
                    </td>
                    <td>
                      <span className="actions">
                        <Button
                          className="square"
                          aria-label={`Monter ${field.label}`}
                          locked={locked}
                          idle={index === 0}
                          busy={reorder.isPending}
                          onClick={() => move(index, -1)}
                        >
                          <Icon name="arrowUp" />
                        </Button>
                        <Button
                          className="square"
                          aria-label={`Descendre ${field.label}`}
                          locked={locked}
                          idle={index === fields.length - 1}
                          busy={reorder.isPending}
                          onClick={() => move(index, 1)}
                        >
                          <Icon name="arrowDown" />
                        </Button>
                        <Button
                          aria-label={`Modifier ${field.label}`}
                          locked={locked}
                          onClick={() => setEditing(field)}
                        >
                          Modifier
                        </Button>
                        {used.includes(field.id) ? (
                          <Button
                            aria-label={`Archiver ${field.label}`}
                            locked={locked}
                            busy={archive.isPending}
                            onClick={() => archive.mutate(field)}
                          >
                            Archiver
                          </Button>
                        ) : (
                          <Button
                            aria-label={`Supprimer ${field.label}`}
                            locked={locked}
                            onClick={() => setDeleting(field)}
                          >
                            Supprimer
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
          <h2>Propriétés archivées</h2>
          <p className="muted">Elles n'apparaissent plus dans les fiches. Leurs valeurs sont gardées.</p>
          <ul className="stack tight">
            {archived.map((field) => (
              <li key={field.id} className="row apart">
                <span>
                  <strong>{field.label}</strong> : {typeText(field, schemas)}
                </span>
                <span className="actions">
                  <Button
                    aria-label={`Restaurer ${field.label}`}
                    locked={locked}
                    busy={restore.isPending}
                    onClick={() => restore.mutate(field)}
                  >
                    Restaurer
                  </Button>
                  {!used.includes(field.id) && (
                    <Button
                      aria-label={`Supprimer ${field.label}`}
                      locked={locked}
                      onClick={() => setDeleting(field)}
                    >
                      Supprimer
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
    <Dialog title={`Supprimer « ${field.label} » ?`} onClose={onClose}>
      <p>
        Aucune fiche ne l'utilise.{" "}
        {field.type === "object" && "Les champs de ce groupe seront supprimés aussi. "}
        On ne pourra pas revenir en arrière.
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          Supprimer la propriété
        </Button>
        <Button onClick={onClose}>Annuler</Button>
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
  const { api } = useTenant();
  const path = `/schemas/${field.schema_id}/fields/${field.id}`;
  const [label, setLabel] = useState(field.label);
  const [required, setRequired] = useState(field.required);
  const [choices, setChoices] = useState(field.options.join("\n"));
  const save = useSchemaChange((input: FieldUpdate) => api("PUT", path, input), onClose);
  const busy = save.isPending;
  return (
    <Dialog title={`Modifier « ${field.label} »`} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (busy) return;
          save.mutate({ label, required, options: choicesOf(choices), position: field.position });
        }}
      >
        <TextInput
          label="Nom"
          required
          value={label}
          onChange={setLabel}
          error={problemOf(save.error, "label")}
        />
        <p className="muted">Type : {typeText(field, schemas)}. Il ne peut plus changer.</p>
        {field.type === "choice" && (
          <Choices value={choices} onChange={setChoices} error={problemOf(save.error, "options")} />
        )}
        <Checkbox label="Obligatoire" checked={required} onChange={setRequired} />
        <ErrorNote error={save.error} />
        <div className="row">
          <Button type="submit" primary busy={busy}>
            Enregistrer
          </Button>
          <Button onClick={onClose}>Annuler</Button>
        </div>
      </form>
    </Dialog>
  );
}

function Choices({
  value,
  onChange,
  error,
}: {
  value: string;
  onChange: (value: string) => void;
  error: string | null;
}) {
  return (
    <Labeled label="Choix possibles" help="Un choix par ligne." error={error}>
      {(attributes) => (
        <textarea
          {...attributes}
          rows={4}
          required
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      )}
    </Labeled>
  );
}

interface AddProps {
  schema: SchemaDetail | undefined;
  /** Creates the schema when its first property is added. */
  create?: () => Promise<Schema>;
}

export function AddField({ schema, create }: AddProps) {
  const { api, can, path } = useTenant();
  const navigate = useNavigate();
  const [label, setLabel] = useState("");
  const [type, setType] = useState<FieldType>("text");
  const [choices, setChoices] = useState("");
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
      setLabel("");
      setChoices("");
      setMultiple(false);
      setRequired(false);
    },
  );
  return (
    <form
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (add.isPending || !can(WRITE)) return;
        add.mutate({
          key: keyFor(label, schema?.fields.map((field) => field.key) ?? []),
          label,
          type,
          multiple,
          required,
          options: type === "choice" ? choicesOf(choices) : [],
          nested_schema_id: null,
          position: null,
        });
      }}
    >
      <h2>Ajouter une propriété</h2>
      <TextInput
        label="Nom"
        placeholder="Exemple : Chiffre d'affaires"
        required
        value={label}
        onChange={setLabel}
        error={problemOf(add.error, "label")}
      />
      <Select
        label="Type"
        help="Le type ne pourra plus changer ensuite."
        value={type}
        onChange={(value) => setType(value as FieldType)}
        options={Object.entries(TYPES).map(([value, { label }]) => ({ value, label }))}
      />
      {type === "choice" && (
        <Choices value={choices} onChange={setChoices} error={problemOf(add.error, "options")} />
      )}
      {type === "object" && (
        <p className="help">
          Exemple : des sites, avec une ville et une surface. Vous choisirez ses champs juste après.
        </p>
      )}
      <Checkbox
        label={type === "object" ? "Répétable dans une fiche" : "Plusieurs valeurs possibles"}
        checked={multiple}
        onChange={setMultiple}
      />
      <Checkbox label="Obligatoire" checked={required} onChange={setRequired} />
      {!problemOf(add.error, "label") && <ErrorNote error={add.error} />}
      <Button type="submit" primary locked={!can(WRITE)} busy={add.isPending}>
        Ajouter la propriété
      </Button>
    </form>
  );
}

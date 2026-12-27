import { useState } from "react";
import { useNavigate } from "react-router";
import type { Schema } from "../../api/types/Schema.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { SchemaInput } from "../../api/types/SchemaInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Dialog, ErrorNote, LinkButton, TextInput } from "../../ui/controls.tsx";
import { useSchemaChange } from "./queries.ts";
import { WRITE } from "./SchemaEditor.tsx";
import { activeFields } from "./values.ts";

/** Address of a structure, relative to the tenant. */
export const structurePath = (id: string) => `proprietes/structures/${id}`;

export function Structures({ schemas }: { schemas: SchemaDetail[] }) {
  const { can, path } = useTenant();
  const [creating, setCreating] = useState(false);
  const locked = !can(WRITE);
  const structures = schemas.filter(({ target, archived_at }) => !target && !archived_at);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>Structures</h2>
        <Button locked={locked} onClick={() => setCreating(true)}>
          Nouvelle structure
        </Button>
      </div>
      <p className="muted">Un groupe d'informations qu'on peut répéter dans une fiche.</p>
      {structures.length > 0 && (
        <ul className="stack tight">
          {structures.map((structure) => (
            <li key={structure.id} className="row apart">
              <span>
                <strong>{structure.name}</strong> :{" "}
                {activeFields(structure)
                  .map((field) => field.label)
                  .join(", ") || "aucune propriété"}
              </span>
              <LinkButton to={path(structurePath(structure.id))} locked={locked}>
                Modifier la structure
              </LinkButton>
            </li>
          ))}
        </ul>
      )}
      {creating && <NewStructure onClose={() => setCreating(false)} />}
    </section>
  );
}

function NewStructure({ onClose }: { onClose: () => void }) {
  const { api, path } = useTenant();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const create = useSchemaChange(
    (input: SchemaInput) => api<Schema>("POST", "/schemas", input),
    (schema) => void navigate(path(structurePath(schema.id))),
  );
  return (
    <Dialog title="Nouvelle structure" onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!create.isPending) create.mutate({ name });
        }}
      >
        <TextInput
          label="Nom"
          help="Au singulier. Vous choisirez ensuite ses propriétés."
          placeholder="Exemple : Site"
          required
          value={name}
          onChange={setName}
        />
        <ErrorNote error={create.error} />
        <div className="row">
          <Button type="submit" primary busy={create.isPending}>
            Créer la structure
          </Button>
          <Button onClick={onClose}>Annuler</Button>
        </div>
      </form>
    </Dialog>
  );
}

import { useState } from "react";
import { useParams } from "react-router";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { SchemaInput } from "../../api/types/SchemaInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  TextInput,
  usePageTitle,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { useSchemaChange, useSchemas } from "./queries.ts";
import { AddField, FieldTable, SchemaLockNote, WRITE } from "./SchemaEditor.tsx";

export function StructurePage() {
  const { id } = useParams();
  const schemas = useSchemas();
  if (schemas.data) {
    const structure = schemas.data.find((schema) => schema.id === id && !schema.target);
    return structure ? (
      <Structure key={structure.id} structure={structure} schemas={schemas.data} />
    ) : (
      <UnknownPage />
    );
  }
  if (schemas.error) {
    return <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />;
  }
  return <Loading />;
}

function Structure({ structure, schemas }: { structure: SchemaDetail; schemas: SchemaDetail[] }) {
  usePageTitle(structure.name);
  const { can, path } = useTenant();
  const [renaming, setRenaming] = useState(false);
  return (
    <div className="stack">
      <BackLink to={path("proprietes")}>Propriétés</BackLink>
      <SchemaLockNote />
      <div className="row apart">
        <div className="page-title">
          <IconTile icon="sliders" color="purple" size="large" />
          <h1>{structure.name}</h1>
        </div>
        <Button locked={!can(WRITE)} onClick={() => setRenaming(true)}>
          Renommer
        </Button>
      </div>
      <p className="muted">
        Les propriétés de cette structure. Un changement s'applique partout où elle est utilisée.
      </p>
      <div className="columns with-form">
        <div className="wide stack">
          <FieldTable schema={structure} schemas={schemas} />
        </div>
        <div className="narrow">
          <AddField schema={structure} schemas={schemas} />
        </div>
      </div>
      {renaming && <Rename structure={structure} onClose={() => setRenaming(false)} />}
    </div>
  );
}

function Rename({ structure, onClose }: { structure: SchemaDetail; onClose: () => void }) {
  const { api } = useTenant();
  const [name, setName] = useState(structure.name);
  const rename = useSchemaChange(
    (input: SchemaInput) => api("PUT", `/schemas/${structure.id}`, input),
    onClose,
  );
  return (
    <Dialog title="Renommer la structure" onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!rename.isPending) rename.mutate({ name });
        }}
      >
        <TextInput label="Nom" required value={name} onChange={setName} />
        <ErrorNote error={rename.error} />
        <div className="row">
          <Button type="submit" primary busy={rename.isPending}>
            Enregistrer
          </Button>
          <Button onClick={onClose}>Annuler</Button>
        </div>
      </form>
    </Dialog>
  );
}

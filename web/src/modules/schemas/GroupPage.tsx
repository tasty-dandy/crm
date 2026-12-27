import { useParams } from "react-router";
import type { Field } from "../../api/types/Field.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { BackLink, LoadFailure, Loading, usePageTitle } from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { groupPath, useSchemas, useUsedFields } from "./queries.ts";
import { AddField, FieldTable, SchemaLockNote } from "./SchemaEditor.tsx";

/** The fields of a property that groups several of them. */
export function GroupPage() {
  const { id } = useParams();
  const schemas = useSchemas();
  const used = useUsedFields();
  if (schemas.data && used.data) {
    const field = schemas.data.flatMap(({ fields }) => fields).find((field) => field.id === id);
    const group = schemas.data.find((schema) => schema.id === field?.nested_schema_id);
    return field && group ? (
      <Group key={field.id} field={field} group={group} schemas={schemas.data} used={used.data} />
    ) : (
      <UnknownPage />
    );
  }
  const failed = [schemas, used].find((query) => query.error);
  if (failed) return <LoadFailure error={failed.error} retry={() => void failed.refetch()} />;
  return <Loading />;
}

interface Props {
  field: Field;
  group: SchemaDetail;
  schemas: SchemaDetail[];
  used: string[];
}

function Group({ field, group, schemas, used }: Props) {
  usePageTitle(field.label);
  const { path } = useTenant();
  // A group can be inside another.
  const owner = schemas.find((schema) => schema.id === field.schema_id);
  const parent = schemas
    .flatMap(({ fields }) => fields)
    .find((other) => other.nested_schema_id === field.schema_id);
  const back = parent
    ? path(groupPath(parent.id))
    : path(`proprietes${owner?.target ? `?table=${owner.target}` : ""}`);
  return (
    <div className="stack">
      <BackLink to={back}>{parent?.label ?? "Propriétés"}</BackLink>
      <SchemaLockNote />
      <div className="page-title">
        <IconTile icon="sliders" color="purple" size="large" />
        <h1>{field.label}</h1>
      </div>
      <p className="muted">
        Les champs de ce groupe
        {field.multiple ? ", à remplir pour chaque ligne ajoutée dans une fiche." : "."}
      </p>
      <div className="columns with-form">
        <div className="wide stack">
          <FieldTable schema={group} schemas={schemas} used={used} />
        </div>
        <div className="narrow">
          <AddField schema={group} />
        </div>
      </div>
    </div>
  );
}

import type { Schema } from "../../api/types/Schema.ts";
import { useTenant } from "../../core/tenant.ts";
import { LoadFailure, Loading, usePageTitle } from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { AddField, FieldTable, SchemaLockNote } from "../schemas/SchemaEditor.tsx";
import { Structures } from "../schemas/Structures.tsx";
import { accountSchema } from "./schema.ts";

export function AccountProperties() {
  usePageTitle("Propriétés des comptes");
  const { tenant, api } = useTenant();
  const schemas = useSchemas();
  if (!schemas.data) {
    return schemas.error ? (
      <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
    ) : (
      <Loading />
    );
  }
  const schema = accountSchema(schemas.data);
  return (
    <div className="stack">
      <SchemaLockNote />
      <div>
        <div className="page-title">
          <IconTile icon="sliders" color="purple" size="large" />
          <h1>Propriétés des comptes</h1>
        </div>
        <p className="muted intro">
          Les informations propres à {tenant.name}, ajoutées à chaque fiche de compte. Elles
          apparaissent dans cet ordre.
        </p>
      </div>
      <div className="columns with-form">
        <div className="wide stack">
          <FieldTable schema={schema} schemas={schemas.data} />
          <Structures schemas={schemas.data} />
        </div>
        <div className="narrow">
          <AddField
            schema={schema}
            schemas={schemas.data}
            create={() => api<Schema>("PUT", "/accounts/schema")}
          />
        </div>
      </div>
    </div>
  );
}

import { useSearchParams } from "react-router";
import type { Schema } from "../../api/types/Schema.ts";
import { useTenant } from "../../core/tenant.ts";
import { LoadFailure, Loading, Select, usePageTitle } from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { useSchemas, useTables, useUsedFields } from "./queries.ts";
import { AddField, FieldTable, SchemaLockNote } from "./SchemaEditor.tsx";

/** The properties a tenant adds to each table of the CRM. */
export function Properties() {
  usePageTitle("Propriétés");
  const { tenant, api } = useTenant();
  const [params, setParams] = useSearchParams();
  const tables = useTables();
  const schemas = useSchemas();
  const used = useUsedFields();
  if (!tables.data || !schemas.data || !used.data) {
    const failed = [tables, schemas, used].find((query) => query.error);
    return failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    );
  }
  const table = tables.data.find(({ target }) => target === params.get("table")) ?? tables.data[0]!;
  const schema = schemas.data.find(({ target }) => target === table.target);
  return (
    <div className="stack">
      <SchemaLockNote />
      <div>
        <div className="page-title">
          <IconTile icon="sliders" color="purple" size="large" />
          <h1>Propriétés</h1>
        </div>
        <p className="muted intro">
          Les champs que {tenant.name} ajoute aux fiches. Ils y apparaissent dans cet ordre.
        </p>
      </div>
      <section className="card stack">
        <div className="table-choice">
          <Select
            label="Table à personnaliser"
            value={table.target}
            onChange={(target) => setParams({ table: target }, { replace: true })}
            options={tables.data.map(({ target, name }) => ({ value: target, label: name }))}
          />
        </div>
        <p className="muted">Champs déjà présents : {table.columns.join(", ")}.</p>
      </section>
      <div className="columns with-form" key={table.target}>
        <div className="wide stack">
          <FieldTable schema={schema} schemas={schemas.data} used={used.data} />
        </div>
        <div className="narrow">
          <AddField
            schema={schema}
            create={() => api<Schema>("PUT", `/schemas/tables/${table.target}`)}
          />
        </div>
      </div>
    </div>
  );
}

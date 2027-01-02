/** What only some records of an object have, in the page of one of them. */
import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import { useBlockFields, useBlockTitle } from "../../core/block.ts";
import type { SuppliedProps } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useKinds } from "../own/queries.ts";
import { type AnyRecord, fieldsOf } from "../records/kind.ts";
import { recordQuery } from "../records/queries.ts";
import { NoLonger, ToComplete } from "../records/specializations.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import { isOwnTarget } from "../schemas/keys.ts";
import { useSchemas } from "../schemas/queries.ts";

/** Read with the record. Nothing at all for one that does not have it. */
export function SpecializationCard({
  table: { object: target, table, labels, key },
  object,
  id,
  at,
}: SuppliedProps & { table: LinkedTable }) {
  const tenant = useTenant();
  const { path } = tenant;
  const kinds = useKinds();
  const own = kinds.data?.find(({ made }) => made?.table === target);
  const kind = own ?? { name: target };
  const record = useQuery({
    ...recordQuery<AnyRecord>(kind, id, at, tenant),
    enabled: own !== undefined || !isOwnTarget(target),
  });
  const schemas = useSchemas();
  const title = useBlockTitle(named(labels));
  const fields = fieldsOf(table, schemas.data ?? []);
  const shown = useBlockFields(fields);
  if (!record.data || !schemas.data) {
    const error = record.error ?? schemas.error ?? kinds.error;
    const retry = () => void Promise.all([record.refetch(), schemas.refetch(), kinds.refetch()]);
    return (
      <section className="card stack">
        <h2>{title}</h2>
        {error ? <LoadFailure error={error} retry={retry} /> : <Loading />}
      </section>
    );
  }
  const its = record.data.specializations?.find((one) => one.key === key);
  const isEmpty = !its || Object.keys(its.extended).length === 0;
  if (!its || (!its.active && isEmpty)) return null;
  const values = <ExtendedValues fields={shown} values={its.extended} schemas={schemas.data} />;
  if (!its.active) {
    return (
      <section className="card">
        <NoLonger labels={labels} title={title}>
          {values}
        </NoLonger>
      </section>
    );
  }
  return (
    <section className="card stack">
      <h2>{title}</h2>
      <ToComplete of={its} fields={fields} />
      {fields.some((field) => !field.archived_at) ? (
        values
      ) : (
        <p className="muted">
          {t.linked.noFieldYet}{" "}
          <Link to={path(`objets/${object}/tables/${table}`)}>{t.linked.seeFields}</Link>
        </p>
      )}
    </section>
  );
}

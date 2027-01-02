/** What the calculated fields of a record tell besides their value. */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useEffect, useRef } from "react";
import { Link } from "react-router";
import type { CalculatedState } from "../../../api/types/CalculatedState.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { GatheredRecords } from "../../../api/types/GatheredRecords.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { COUNTED_BY } from "../countedBy.ts";
import { useTarget } from "../FieldText.tsx";
import { useSchemas } from "../queries.ts";
import { isCalculated } from "./pieces.ts";

/** While a result is being worked out. */
const SOON = 2_000;

const States = createContext<CalculatedState[]>([]);

interface Props {
  kind: { name: string; one: string };
  id: string;
  /** Not as it was. */
  now: boolean;
  children: ReactNode;
}

/** Around what shows a record. It is read again once a result that was awaited is there. */
export function WithStates({ kind, id, now, children }: Props) {
  const { tenant, api } = useTenant();
  const client = useQueryClient();
  const some = useSchemas().data?.some(({ fields }) => fields.some(isCalculated)) === true;
  const { data } = useQuery({
    // Read again with the record.
    queryKey: [tenant.id, kind.name, id, "calculated"],
    queryFn: () =>
      api<CalculatedState[]>("GET", `/schemas/formulas/records/${encodeURIComponent(kind.one)}/${id}`),
    enabled: now && some,
    refetchInterval: ({ state }) => (state.data?.some(({ pending }) => pending) ? SOON : false),
  });
  const waits = data?.some(({ pending }) => pending) === true;
  const waited = useRef(false);
  useEffect(() => {
    if (waited.current && !waits) void client.invalidateQueries({ queryKey: [tenant.id, kind.name] });
    waited.current = waits;
  }, [waits, client, tenant.id, kind.name]);
  return <States value={(now && data) || NONE}>{children}</States>;
}

const NONE: CalculatedState[] = [];

/** Under a value: where it comes from, and whether another one is on its way. */
export function CalculatedFrom({ field }: { field: Field }) {
  const state = useContext(States).find((one) => one.field === field.id);
  if (!state) return null;
  const { pending, gathered } = state;
  return (
    <>
      {pending && (
        <div className="help plain">
          <output>{t.formulas.pending}</output>
        </div>
      )}
      {gathered && <Counted {...gathered} />}
    </>
  );
}

function Counted({ count, names, guard, list, counted_by }: GatheredRecords) {
  const { path } = useTenant();
  const there = useTarget(list ?? "").path;
  const asked = new URLSearchParams({ [COUNTED_BY]: counted_by });
  return (
    <div className="help plain">
      {t.formulas.counted(named(names), count, guard && named(guard))}
      {there && count > 0 && (
        <>
          {" "}
          <Link to={`${path(there)}?${asked}`}>{t.formulas.seeThem}</Link>
        </>
      )}
    </div>
  );
}

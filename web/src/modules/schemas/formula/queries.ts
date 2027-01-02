import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { FormulaChoices } from "../../../api/types/FormulaChoices.ts";
import type { FormulaDraft } from "../../../api/types/FormulaDraft.ts";
import type { FormulaPiece } from "../../../api/types/FormulaPiece.ts";
import type { FormulaResults } from "../../../api/types/FormulaResults.ts";
import type { FormulaTrial } from "../../../api/types/FormulaTrial.ts";
import type { FormulaTried } from "../../../api/types/FormulaTried.ts";
import { useTenant } from "../../../core/tenant.ts";
import { useSettled } from "../../../ui/useSettled.ts";

/** What a formula of this table can be made of. `field`: the one that has it, if it is there. */
export function useFormulaChoices(target: string, field: string | null, enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    // Read again with the fields and the guards.
    queryKey: [tenant.id, "schemas", "formulas", target, field],
    queryFn: () =>
      api<FormulaChoices>("GET", `/schemas/formulas/${target}${field ? `?field=${field}` : ""}`),
    enabled,
  });
}

/** What it gives for real records, once the typing pauses. Nothing is saved. */
export function useFormulaTrial(
  target: string,
  { field, type, formula }: { field: string | null; type: FieldType; formula: FormulaPiece[] },
) {
  const { tenant, api } = useTenant();
  const said = JSON.stringify({ field, type, formula } satisfies FormulaTrial);
  const settled = useSettled(said);
  const tried = useQuery({
    queryKey: [tenant.id, "formulas", "try", target, settled],
    queryFn: () =>
      api<FormulaTried>("POST", `/schemas/formulas/${target}/try`, JSON.parse(settled) as FormulaTrial),
    enabled: formula.length > 0,
    placeholderData: keepPreviousData,
    retry: false,
    gcTime: 0,
  });
  return { ...tried, waits: said !== settled || tried.isFetching };
}

/** The calculated fields of what is being typed. */
export function useResults(target: string, draft: FormulaDraft, enabled: boolean) {
  const { tenant, api } = useTenant();
  const settled = useSettled(JSON.stringify(draft));
  return useQuery({
    queryKey: [tenant.id, "formulas", "results", target, settled],
    queryFn: () =>
      api<FormulaResults>("POST", `/schemas/formulas/${target}/results`, JSON.parse(settled) as FormulaDraft),
    enabled,
    placeholderData: keepPreviousData,
    retry: false,
    gcTime: 0,
  });
}

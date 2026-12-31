import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { NormTried } from "../../../api/types/NormTried.ts";
import type { NormTry } from "../../../api/types/NormTry.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import type { Property } from "../../../property-grid/index.ts";

const TRY = "try";

/** Tells whether a value would be accepted: the server says it, as for the records. */
export function useTry(rule: Omit<NormTry, "value"> | null) {
  const { tenant, api } = useTenant();
  const [value, setValue] = useState("");
  const typed = rule && value.trim() ? JSON.stringify({ ...rule, value }) : "";
  // Only once the typing pauses.
  const [asked, setAsked] = useState(typed);
  useEffect(() => {
    const timer = setTimeout(() => setAsked(typed), 300);
    return () => clearTimeout(timer);
  }, [typed]);
  const { data, error } = useQuery({
    queryKey: [tenant.id, "schemas", "try", asked],
    queryFn: () => api<NormTried>("POST", "/schemas/norms/try", JSON.parse(asked) as NormTry),
    enabled: asked !== "",
  });
  const status = () => {
    if (!typed || asked !== typed) return undefined;
    if (error) return { tone: "error", text: messageOf(error) } as const;
    if (!data) return undefined;
    return data.accepted
      ? ({ tone: "success", text: t.norms.accepted } as const)
      : ({ tone: "error", text: t.norms.refused } as const);
  };
  const property: Property = {
    key: TRY,
    label: t.norms.value,
    group: TRY,
    type: "text",
    status: status(),
  };
  return {
    groups: rule ? [{ key: TRY, label: t.norms.try }] : [],
    properties: rule ? [property] : [],
    values: { [TRY]: value },
    /** Whether this property is the one to try. */
    onChange(key: string, entered: unknown) {
      if (key !== TRY) return false;
      setValue(String(entered ?? ""));
      return true;
    },
  };
}

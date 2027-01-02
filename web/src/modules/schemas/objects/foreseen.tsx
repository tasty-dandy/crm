import { useQuery } from "@tanstack/react-query";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { OwnObject } from "../../../api/types/OwnObject.ts";
import type { RetentionForeseen } from "../../../api/types/RetentionForeseen.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Group } from "../../../property-grid/index.ts";
import { dayAndYearOf } from "../../../ui/format.ts";
import { FROM, type Retention } from "./retention.ts";

/** What the duration that is typed would do to the records that are there. */
export function useForeseen(
  object: OwnObject,
  { retention_years: years = null, retention_from: from = null }: Retention,
  { parameters }: ActionForm,
): { note: Group["note"]; waits: boolean } {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams();
  if (years !== null) query.set("years", `${years}`);
  if (from !== null) query.set("from", from);
  const address = `/schemas/modules/${object.module}/objects/${object.key}/retention`;
  const { data, error } = useQuery({
    queryKey: [tenant.id, "schemas", "retention", object.id, `${query}`],
    queryFn: () => api<RetentionForeseen>("GET", `${address}?${query}`),
  });
  const changed = years !== object.retention_years || from !== object.retention_from;
  // Nobody saves it before they can read what goes with it.
  const waits = changed && !data && !error;
  if (error) return { note: { tone: "warning", text: messageOf(error) }, waits };
  if (!data) return { note: undefined, waits };
  const texts = t.retention;
  const { personal, empties, added, leaves_from, undated } = data;
  const told = [
    years === null && personal > 0 && <span key="endless">{texts.endless(personal)}</span>,
    added !== null && added > 0 && (
      <span key="added">
        <strong>{texts.more(added)}</strong>{" "}
        {texts.from(added, dayAndYearOf(leaves_from), empties)}
      </span>
    ),
  ].filter(Boolean);
  const dates = parameters.find(({ key }) => key === FROM)?.choices ?? [];
  const date = dates.find(({ value }) => value === from)?.names;
  const kept = undated !== null && undated > 0 && (
    <span key="undated">{texts.undated(undated, date ? named(date) : "")}</span>
  );
  if (told.length === 0 && !kept) return { note: undefined, waits };
  return {
    note: {
      tone: told.length > 0 ? "warning" : "state",
      text: (
        <span className="notices">
          {told}
          {kept}
        </span>
      ),
    },
    waits,
  };
}

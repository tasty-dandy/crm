import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { WidgetColumn } from "../../api/types/WidgetColumn.ts";
import { useCountryName } from "../../core/countries.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { calendarDate, lasting } from "../../ui/format.ts";
import { useTeams } from "../../core/queries.ts";
import { useMemberNames } from "../records/owner.tsx";
import { useLists } from "../schemas/queries.ts";
import { isKeyWithdrawn, pathName } from "../schemas/valueTree.ts";

export type ValueText = (column: WidgetColumn, value: JsonValue | undefined) => string;

/** How a value is written. Empty without a value. */
export function useValueText(): ValueText {
  const lists = useLists().data;
  const country = useCountryName();
  const member = useMemberNames();
  const teams = useTeams().data;

  function one({ kind, list, choices }: WidgetColumn, value: JsonValue): string {
    if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
    if (typeof value === "number") return kind === "duration" ? lasting(value) : number(value);
    const text = String(value);
    if (kind === "date") return calendarDate(text);
    if (kind === "country") return country(text);
    if (kind === "person") return member(text);
    if (kind === "team") return teams?.find(({ id }) => id === text)?.name ?? "…";
    if (kind === "choice") {
      const choice = choices.find(({ key }) => key === text);
      return choice ? named(choice.labels) : text;
    }
    if (list !== null) {
      const known = lists?.find(({ key }) => key === list);
      const found = known?.values.find(({ key }) => key === text);
      if (known && found) return pathName(known.values, found.id);
      const former = known?.former.find(({ key }) => key === text);
      return former ? named(former.labels) : text;
    }
    return text;
  }

  return (column, value) => {
    if (value === undefined || value === null) return "";
    const values = Array.isArray(value) ? value : [value];
    return values.map((item) => one(column, item)).join(", ");
  };
}

/** Whether a value was withdrawn from its list since. */
export function useWithdrawnValue(): (column: WidgetColumn, value: JsonValue | undefined) => boolean {
  const lists = useLists().data;
  return ({ list, kind }, value) => {
    const known = lists?.find(({ key }) => key === list);
    if (!known || kind === "choice" || value === undefined || value === null) return false;
    const values = Array.isArray(value) ? value : [value];
    return values.some((one) => isKeyWithdrawn(known.values, String(one)));
  };
}

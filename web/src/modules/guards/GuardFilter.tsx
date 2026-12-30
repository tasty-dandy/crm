import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button } from "../../ui/controls.tsx";
import { useGuards } from "./queries.ts";

/** Only the records that meet a guard are shown. */
export function GuardFilter({ guard, onClear }: { guard: string; onClear: () => void }) {
  const found = useGuards().data?.find(({ key }) => key === guard);
  return (
    <span className="row">
      <span>
        {t.guards.meeting} <strong>{found ? named(found.labels) : guard}</strong>
      </span>
      <Button onClick={onClear}>{t.guards.seeAll}</Button>
    </span>
  );
}

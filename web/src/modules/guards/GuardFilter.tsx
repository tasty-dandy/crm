import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { useGuards } from "./queries.ts";

/** Only the records that meet a guard are shown, until it is taken away. */
export function GuardFilter({ guard, onClear }: { guard: string; onClear: () => void }) {
  const found = useGuards().data?.find(({ key }) => key === guard);
  const name = found ? named(found.labels) : guard;
  return (
    <ul className="chosen">
      <li>
        {t.guards.filter(name)}
        <button
          type="button"
          aria-label={t.common.removeThis(t.guards.filter(name))}
          onClick={onClear}
        >
          ×
        </button>
      </li>
    </ul>
  );
}

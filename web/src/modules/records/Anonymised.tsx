import type { ContactAnonymised } from "../../api/types/ContactAnonymised.ts";
import { t } from "../../i18n/index.ts";
import { dayAndYearOf } from "../../ui/format.ts";

/** Instead of what is said above a record that can change. */
export function Anonymised({ at, by }: ContactAnonymised) {
  return (
    <output className="banner info">
      <span>
        <strong>{t.retention.by(dayAndYearOf(at), by)}</strong> {t.retention.closed}
      </span>
    </output>
  );
}

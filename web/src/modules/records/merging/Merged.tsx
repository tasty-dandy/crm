/** A record that was merged into another one is only read, and leads to it. */
import { Link } from "react-router";
import type { MergedInto } from "../../../api/types/MergedInto.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { dayAndYearOf } from "../../../ui/format.ts";
import { Icon } from "../../../ui/Icon.tsx";
import { useRecordName } from "../../schemas/queries.ts";
import { type RecordKind, targetOf } from "../kind.ts";

export function MergedNote({ kind, merged }: { kind: RecordKind<string>; merged: MergedInto }) {
  const { path } = useTenant();
  const into = useRecordName(targetOf(kind), merged.id);
  const texts = t.merging;
  return (
    <output className="banner warm">
      <Icon name="box" size={20} />
      <span>
        <strong>
          {texts.into}{" "}
          {into ? (
            <Link className="link" to={path(`${kind.path}/${merged.id}`)}>
              {into.name}
            </Link>
          ) : into === null ? (
            t.links.hidden
          ) : (
            t.links.reading
          )}{" "}
          {texts.when(dayAndYearOf(merged.merged_at), merged.merged_by)}
        </strong>{" "}
        {texts.onlyRead}
      </span>
    </output>
  );
}

/** Beside its name. */
export const MergedChip = ({ merged }: { merged: MergedInto | null | undefined }) =>
  merged ? <span className="chip inactive">{t.merging.merged}</span> : null;

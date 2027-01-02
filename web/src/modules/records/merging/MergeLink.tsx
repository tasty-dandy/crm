import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { LinkButton } from "../../../ui/controls.tsx";
import { useTarget } from "../../schemas/FieldText.tsx";
import { ownObjectOf } from "../../schemas/keys.ts";
import { usePause } from "../lock.tsx";
import { mergeAddress } from "./address.ts";

interface Record {
  /** Name in the schemas of its object. */
  target: string;
  id: string;
  name: string;
}

/** Beside records that are the same one, for who can merge them. */
export function MergeLink({ records: [one, other] }: { records: Record[] }) {
  const { can, path } = useTenant();
  const paused = usePause();
  const to = useTarget(one?.target ?? "").path;
  if (!one || !other || to === null || !can(`${ownObjectOf(one.target)}.merge`)) return null;
  return (
    <LinkButton
      writes
      locked={paused}
      to={path(mergeAddress(`${to}/${one.id}`, other.id))}
      aria-label={t.merging.these(one.name, other.name)}
    >
      {t.merging.merge}
    </LinkButton>
  );
}

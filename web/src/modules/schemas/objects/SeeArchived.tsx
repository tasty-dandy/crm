import { Link } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { pathToArchive } from "./archives.ts";

/** Below what a new module or object is refused for: one that is archived has its key. */
export function SeeArchived({
  error,
  what,
}: {
  error: unknown;
  what: Pick<ModuleArchive, "kind" | "module" | "key">;
}) {
  const { path } = useTenant();
  const reason = error instanceof ApiError ? error.reason : null;
  const taken = reason?.reason === "module_key_taken" || reason?.reason === "object_key_taken";
  if (!taken || !reason.archived) return null;
  return (
    <Link to={path(pathToArchive({ ...what, object: null }))}>
      {what.kind === "module" ? t.removal.seeModule : t.removal.seeObject}
    </Link>
  );
}

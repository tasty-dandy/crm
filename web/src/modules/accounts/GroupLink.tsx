import { Link } from "react-router";
import { ApiError } from "../../api/error.ts";
import { useTenant } from "../../core/tenant.ts";
import { useAccount } from "./queries.ts";
import { t } from "../../i18n/index.ts";

/** Name of the group a company belongs to. */
export function GroupLink({ id }: { id: string }) {
  const { path } = useTenant();
  const group = useAccount(id);
  // Out of what the person sees.
  if (group.error instanceof ApiError && group.error.status === 404) return t.accounts.hiddenGroup;
  return <Link to={path(`comptes/${id}`)}>{group.data?.name ?? t.accounts.seeGroup}</Link>;
}

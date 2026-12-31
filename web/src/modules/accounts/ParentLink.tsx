import { Link } from "react-router";
import { ApiError } from "../../api/error.ts";
import { useTenant } from "../../core/tenant.ts";
import { useAccount } from "./queries.ts";
import { t } from "../../i18n/index.ts";

/** Out of what the person sees. */
export const isHidden = (error: unknown) => error instanceof ApiError && error.status === 404;

/** Name of the account that another one is under. */
export function ParentLink({ id }: { id: string }) {
  const { path } = useTenant();
  const parent = useAccount(id);
  if (isHidden(parent.error)) return t.accounts.hiddenParent;
  return <Link to={path(`comptes/${id}`)}>{parent.data?.name ?? t.accounts.seeParent}</Link>;
}

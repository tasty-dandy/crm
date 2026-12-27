import { Link } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { useAccount } from "./queries.ts";

/** Name of the group a company belongs to. */
export function GroupLink({ id }: { id: string }) {
  const { path } = useTenant();
  const group = useAccount(id);
  return <Link to={path(`societes/${id}`)}>{group.data?.name ?? "Voir le groupe"}</Link>;
}

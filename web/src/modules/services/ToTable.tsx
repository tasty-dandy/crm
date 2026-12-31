import { Navigate, useParams } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { pathTo } from "../schemas/objects/place.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { useFills } from "./queries.ts";

/** What uses a service leads to the table that it fills in. */
export function ToTable() {
  const { id } = useParams();
  const { path } = useTenant();
  const fills = useFills();
  const structure = useStructure();
  const failed = fills.error ?? structure.error;
  if (!fills.data || !structure.data) {
    const retry = () => void Promise.all([fills.refetch(), structure.refetch()]);
    return failed ? <LoadFailure error={failed} retry={retry} /> : <Loading />;
  }
  const fill = fills.data.find((one) => one.id === id);
  const table = structure.data.tables.find(({ target }) => target !== null && target === fill?.target);
  const to = table ? pathTo(table.object, { kind: "table", table: table.key }) : "objets";
  return <Navigate to={path(to)} replace />;
}

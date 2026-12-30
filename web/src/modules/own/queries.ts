import { useOwnObjects } from "../schemas/queries.ts";
import { kindsOf } from "./kind.ts";

/** The objects that the tenant made. */
export function useKinds() {
  const { data, error, refetch } = useOwnObjects();
  return { data: data && kindsOf(data), error, refetch };
}

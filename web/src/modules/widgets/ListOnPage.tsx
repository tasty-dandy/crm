import type { RecordList } from "../../api/types/RecordList.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { OwnList } from "../own/OwnList.tsx";
import { useKinds } from "../own/queries.ts";

/** All the records of a type, among what else is on a page. */
export function ListOnPage({
  list: { key, object, columns },
  page,
  arranged = false,
}: {
  list: RecordList;
  /** Its name. */
  page: string;
  /** Whether it is being arranged, not used. */
  arranged?: boolean;
}) {
  const { data, error, refetch } = useKinds();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const kind = data.find(({ name }) => name === object);
  return kind ? <OwnList kind={kind} chosen={columns} within={{ key, page, arranged }} /> : null;
}

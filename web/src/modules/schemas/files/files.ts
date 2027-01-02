/** What is known of a file. */
import { ApiError } from "../../../api/error.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import type { StoredFile } from "../../../api/types/StoredFile.ts";
import { t } from "../../../i18n/index.ts";
import { dayNear, fileSize } from "../../../ui/format.ts";
import { actorName } from "../../records/changes.ts";

/** At most, in a field. */
export const MOST = 50;
/** As the server counts. */
const MEGABYTE = 1_000_000;

/** The ids of a value, whether the field has several or not. */
export const idsOf = (value: JsonValue | undefined): string[] =>
  (Array.isArray(value) ? value : [value]).filter((id) => typeof id === "string" && id !== "") as string[];

/** What it holds can be read. */
export const isThere = (file: StoredFile | null | undefined): file is StoredFile =>
  file?.state === "here" || file?.state === "removed";

/** It opens in the page. The others are downloaded. */
export const opensHere = ({ image, media_type }: StoredFile) =>
  image || media_type === "application/pdf";

/** « PDF », « XLSX »: the end of its name, as the server checked it. */
export function badgeOf({ name }: Pick<StoredFile, "name">): string {
  const end = /\.([^.]{1,5})$/.exec(name)?.[1];
  return end ? end.toUpperCase() : "…";
}

/** « 1,2 Mo · Claire, hier ». */
export function detailOf({ bytes, actor, actor_name, uploaded_at }: StoredFile): string {
  const size = fileSize(bytes);
  if (!actor || !uploaded_at) return size;
  return t.schemas.files.sent(size, actorName(actor, actor_name), dayNear(uploaded_at));
}

/** Why it would be refused, for what can be told before it leaves. The server checks it all. */
export function refusedFile({ accepts, max_size }: Field, file: Pick<File, "size" | "type">): ApiError | null {
  const refused = (reason: NonNullable<ApiError["reason"]>) => new ApiError(0, "invalid", null, reason);
  const max = (max_size ?? 0) * MEGABYTE;
  if (file.size > max) return refused({ reason: "file_too_large", max });
  const image = file.type.startsWith("image/");
  if (accepts === "images" && file.type && !image) return refused({ reason: "images_only" });
  if (accepts === "documents" && image) return refused({ reason: "documents_only" });
  return null;
}

import { t } from "../../i18n/index.ts";
import { ToRecord } from "../schemas/FieldText.tsx";
import { useRecordName } from "../schemas/queries.ts";
import { nameText } from "../schemas/values.ts";
import type { Line } from "./changes.ts";

/** « Ticket : Livrer la tireuse », that leads there for whoever sees it. */
export function Made({ target, id, object }: NonNullable<Line["records"]>[number]) {
  const record = useRecordName(target, id);
  const text = object + t.common.colon + nameText(record);
  return (
    <span>
      {record ? (
        <ToRecord target={target} id={id}>
          {text}
        </ToRecord>
      ) : (
        text
      )}
    </span>
  );
}

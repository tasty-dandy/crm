/** What comes with a module only leads to what comes with one: people alone know the rest. */
import { useState } from "react";
import { plain } from "../../../core/eventSearch.ts";
import type { Field } from "../../../api/types/Field.ts";
import { t } from "../../../i18n/index.ts";
import { Chooser } from "../../records/Picker.tsx";
import { useTarget } from "../FieldText.tsx";
import { isOwnTarget, ownTableName } from "../keys.ts";
import { chosenIn, type LinkInputProps } from "../LinkInput.tsx";
import { useOwnObjects } from "../queries.ts";
import { useReferences } from "./queries.ts";

/** Those of its fields that it can fill. Its links never have to be. */
export const ofReference = (fields: Field[]) =>
  fields
    .filter(({ target }) => target === null || isOwnTarget(target))
    .map((field) => (field.type === "link" ? { ...field, required: false } : field));

/** Chooses among the reference data of the object that a link leads to. */
export function DeliveredLink(props: LinkInputProps) {
  const { target } = props.field;
  const object = useOwnObjects().data?.find((one) => ownTableName(one) === target);
  const { label } = useTarget(target!);
  const [search, setSearch] = useState("");
  const found = useReferences(object);
  return (
    <Chooser
      {...chosenIn(props)}
      search={search}
      onSearch={setSearch}
      searchLabel={t.links.search(label)}
      noMatch={`${t.links.noneDelivered} ${t.links.delivered}`}
      found={found}
      choices={found.data
        ?.filter(({ name }) => plain(name).includes(plain(search)))
        .map(({ record_id, name }) => ({ id: record_id, name }))}
      onChange={(choice) => props.onChange(choice?.id ?? "")}
    />
  );
}

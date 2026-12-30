/** The record that something is seen with while it is set. Only an example: nothing is saved. */
import { useState } from "react";
import type { GuardRecord } from "../../api/types/GuardRecord.ts";
import { t } from "../../i18n/index.ts";
import { Button, Dialog, ErrorNote } from "../../ui/controls.tsx";
import { SearchBox } from "../records/SearchBox.tsx";
import { useExamples } from "./arrange/queries.ts";

/** `object`: type of the record. `id`: the one that was chosen, the first one otherwise. */
export function useExample(object: string | null, id: string | null) {
  const examples = useExamples(object, {});
  const chosen = useExamples(object, { id: id ?? "" });
  const record =
    (id === null ? examples.data?.[0] : chosen.data?.find((one) => one.id === id)) ?? null;
  return { record, first: examples.data };
}

const OTHER = "other";

export function ExampleChoice({
  label,
  object,
  record,
  first = [],
  onChange,
}: {
  label: string;
  object: string;
  record: GuardRecord | null;
  first: GuardRecord[] | undefined;
  onChange: (id: string) => void;
}) {
  const [searching, setSearching] = useState(false);
  const records = [
    ...(record && !first.some(({ id }) => id === record.id) ? [record] : []),
    ...first,
  ];
  return (
    <>
      <label className="arrange-with">
        {label}
        <select
          value={record?.id ?? ""}
          onChange={({ target }) =>
            target.value === OTHER ? setSearching(true) : onChange(target.value)
          }
        >
          {!record && <option value="">{t.objects.choose}</option>}
          {records.map(({ id, name }) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
          <option value={OTHER}>{t.arrange.otherRecord}</option>
        </select>
      </label>
      {searching && (
        <OtherRecord
          object={object}
          onChoose={(id) => {
            onChange(id);
            setSearching(false);
          }}
          onClose={() => setSearching(false)}
        />
      )}
    </>
  );
}

function OtherRecord({
  object,
  onChoose,
  onClose,
}: {
  object: string;
  onChoose: (id: string) => void;
  onClose: () => void;
}) {
  const [search, setSearch] = useState("");
  const found = useExamples(object, { search });
  return (
    <Dialog title={t.arrange.otherRecord} onClose={onClose}>
      <SearchBox label={t.arrange.findRecord} value={search} onChange={setSearch} />
      <ErrorNote error={found.error} />
      {found.data?.length === 0 && <p className="muted">{t.arrange.noRecordMatch}</p>}
      <ul className="stack tight arrange-records">
        {found.data?.map(({ id, name }) => (
          <li key={id}>
            <button type="button" className="link" onClick={() => onChoose(id)}>
              {name}
            </button>
          </li>
        ))}
      </ul>
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

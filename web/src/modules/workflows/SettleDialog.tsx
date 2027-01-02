/** Before a record goes on: what the CRM found of the records that this makes, and what it will do. */
import { useRef, useState } from "react";
import type { RecordToSettle } from "../../api/types/RecordToSettle.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital, enumeration } from "../../i18n/words.ts";
import { Button, Dialog, ErrorNote, Select } from "../../ui/controls.tsx";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import "./workflows.css";
import { type Choices, choicesOf, CREATE_ANYWAY, leftToChoose } from "./settling.ts";

export function SettleDialog({
  name,
  button,
  records,
  error,
  busy,
  onGo,
  onClose,
}: {
  name: string;
  /** What the button says. */
  button: string;
  records: RecordToSettle[];
  error: unknown;
  busy: boolean;
  onGo: (settled: Choices) => void;
  onClose: () => void;
}) {
  const texts = t.workflows.settling;
  const [chosen, setChosen] = useState<Record<string, string>>({});
  /** They tried to go on: what is missing is told. */
  const [tried, setTried] = useState(0);
  const form = useRef<HTMLFormElement>(null);
  const left = leftToChoose(records, chosen);
  // Each try leads back to the first one that is missing.
  useFocusOnRefusal(tried, form);
  return (
    <Dialog title={name} onClose={onClose}>
      <form
        ref={form}
        noValidate
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (busy) return;
          if (left.length > 0) setTried(tried + 1);
          else onGo(choicesOf(records, chosen));
        }}
      >
        <p className="muted">{texts.help}</p>
        {/* On a phone, nothing that can be done is out of sight. */}
        <div className="table-card workflow-settling">
          <table aria-label={name}>
            <thead>
              <tr>
                <th scope="col">{texts.record}</th>
                <th scope="col">{texts.found}</th>
                <th scope="col">{texts.next}</th>
              </tr>
            </thead>
            <tbody>
              {records.map((record) => (
                <tr key={record.action}>
                  <th scope="row">{capital(named(record.object))}</th>
                  <td data-label={texts.found}>
                    <Found record={record} />
                  </td>
                  <td data-label={texts.next}>
                    <Next
                      record={record}
                      chosen={chosen[record.action] ?? ""}
                      problem={tried > 0 && left.includes(record)}
                      onChoose={(one) => setChosen({ ...chosen, [record.action]: one })}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <ErrorNote error={error} />
        <div className="row">
          <Button type="submit" primary writes busy={busy}>
            {button}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

function Found({ record: { always_new, same, name, candidates } }: { record: RecordToSettle }) {
  const texts = t.workflows.settling;
  const sameText = (fields: RecordToSettle["candidates"][number]["fields"]) =>
    fields.length > 0 && <span className="muted">{texts.same(enumeration(fields.map(named)))}</span>;
  if (same) {
    return (
      <span className="stack tight">
        <span>
          <span className="chip customer">{texts.exists}</span> {name ?? texts.hidden}
        </span>
        {sameText(same)}
      </span>
    );
  }
  if (candidates.length === 0) {
    return (
      <span>
        <span className="chip inactive">{texts.nothing}</span> {always_new && texts.alwaysNew}
      </span>
    );
  }
  return (
    <ul className="stack tight">
      {candidates.map((one) => (
        <li key={one.id} className="stack tight">
          <span>
            <span className={`chip ${one.same ? "customer" : "prospect"}`}>
              {one.same ? texts.exists : texts.looks}
            </span> {one.name}{" "}
            {one.archived && <span className="chip inactive">{t.duplicates.alike.archived}</span>}
          </span>
          {sameText(one.fields)}
        </li>
      ))}
    </ul>
  );
}

function Next({
  record: { same, name, object, candidates },
  chosen,
  problem,
  onChoose,
}: {
  record: RecordToSettle;
  chosen: string;
  problem: boolean;
  onChoose: (chosen: string) => void;
}) {
  const texts = t.workflows.settling;
  if (same) {
    return (
      <span className="stack tight">
        <span>{name ? texts.use(name) : texts.useHidden}</span>
        <span className="muted">{texts.filled}</span>
      </span>
    );
  }
  if (candidates.length === 0) return <span>{texts.create(name)}</span>;
  return (
    <Select
      label={texts.choice(name ?? capital(named(object)))}
      value={chosen}
      error={problem ? t.reasons.required : null}
      {...(chosen && chosen !== CREATE_ANYWAY && { help: texts.filled })}
      options={[
        { value: "", label: texts.choose },
        ...candidates.map(({ id, name, archived }) => ({
          value: id,
          label: archived ? texts.restore(name) : texts.use(name),
        })),
        { value: CREATE_ANYWAY, label: texts.anyway(name) },
      ]}
      onChange={onChoose}
    />
  );
}

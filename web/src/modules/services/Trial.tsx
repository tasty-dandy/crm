/** Calling a service while someone sets it. The server does it, never this page. */
import { useState } from "react";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Checkbox, ErrorNote, Select, TextInput } from "../../ui/controls.tsx";
import { type DraftOutput, givenAs, keysOf, resultText, samplesOf, type ServiceSettings } from "./draft.ts";

interface Props {
  settings: ServiceSettings;
  trial: ServiceTrial | null;
  busy: boolean;
  error: unknown;
  problem: (field: string) => string | null;
  onTry: (inputs: Record<string, unknown>) => void;
  /** In a copy, for one that changes something elsewhere. `set`: once it is saved. */
  live: { on: boolean; set: ((on: boolean) => void) | null } | null;
}

export function Trial({ settings, trial, busy, error, problem, onTry, live }: Props) {
  const [typed, setTyped] = useState<Record<number, string>>({});
  const { inputs, outputs } = settings;
  const keys = keysOf(inputs).map((key, index) => key || `unnamed_${inputs[index]!.id}`);
  const texts = t.services;
  return (
    <section className="card stack tight" aria-label={texts.try}>
      <h2>{texts.try}</h2>
      {live && (
        <>
          {!live.on && <p className="banner plain">{texts.notSent}</p>}
          <Checkbox
            label={texts.callReally}
            checked={live.on}
            disabled={live.set === null}
            {...(live.set === null && { help: texts.callReallyFirst })}
            onChange={(on) => live.set?.(on)}
          />
        </>
      )}
      <form
        noValidate
        className="service-line"
        onSubmit={(event) => {
          event.preventDefault();
          if (busy) return;
          onTry(Object.fromEntries(inputs.map(({ id, type }, index) => [keys[index]!, givenAs(type, typed[id] ?? "")])));
        }}
      >
        {inputs.map(({ id, labels, type }, index) => {
          const common = {
            label: named(labels) || texts.unnamed,
            value: typed[id] ?? "",
            onChange: (value: string) => setTyped({ ...typed, [id]: value }),
            error: problem(`inputs.${keys[index]!}`),
          };
          if (type === "boolean") {
            const options = [
              { value: "", label: t.common.notFilled },
              { value: "true", label: t.common.yes },
              { value: "false", label: t.common.no },
            ];
            return <Select key={id} {...common} options={options} />;
          }
          if (type === "date") return <TextInput key={id} {...common} type="date" max="9999-12-31" />;
          return (
            <TextInput key={id} {...common} {...(type === "number" && { inputMode: "decimal" })} />
          );
        })}
        <Button type="submit" primary data-continues busy={busy}>
          {texts.call}
        </Button>
      </form>
      <ErrorNote error={error} />
      <div aria-live="polite" className="stack tight">
        {trial && !busy && <Result trial={trial} outputs={outputs} />}
      </div>
    </section>
  );
}

function Result({ trial, outputs }: { trial: ServiceTrial; outputs: DraftOutput[] }) {
  const { failure, example, results, received } = trial;
  const texts = t.services;
  if (failure) return <p className="banner alert">{textOf(failure)}</p>;
  // Its columns may have changed since: only what is still known is shown.
  const known = results.map((one) => resultText(one, keysOf(outputs))).filter((line) => line !== "");
  // What was kept since, of the result that is shown to choose from.
  const lines = known.length > 0 ? known : [samplesOf(received, outputs)].filter((line) => line !== "");
  const [first] = lines;
  const what = example ? texts.exampleAnswer : texts.answer;
  if (lines.length === 0) {
    return (
      <p className="banner good">
        {what}
        {t.common.colon}
        {received.length > 0 ? texts.choose : texts.nothing}
      </p>
    );
  }
  return (
    <>
      <p className="banner good">
        {what}
        {t.common.colon}
        {first}
      </p>
      {lines.length > 1 && (
        <ul className="bullets">
          {lines.slice(1).map((line, index) => (
            // They may be the same, and never move.
            // oxlint-disable-next-line react/no-array-index-key
            <li key={index}>{line}</li>
          ))}
        </ul>
      )}
    </>
  );
}

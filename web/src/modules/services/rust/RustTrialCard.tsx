/** Trying a service in Rust: it only computes, and nothing is saved anywhere. */
import { useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Action } from "../../../api/types/Action.ts";
import type { RustAction } from "../../../api/types/RustAction.ts";
import type { RustField } from "../../../api/types/RustField.ts";
import type { RustServiceView } from "../../../api/types/RustServiceView.ts";
import type { RustTrial } from "../../../api/types/RustTrial.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf, textOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import { Button, ErrorNote, Select, TextInput } from "../../../ui/controls.tsx";
import { rustAddress } from "./queries.ts";
import { givenTo, isNumber, lacking, shownValue, type TypedValues } from "./values.ts";

export function RustTrialCard({ service, action }: { service: RustServiceView; action: Action<RustAction> }) {
  const texts = t.rust;
  const { perform } = useTenant();
  const { inputs, outputs } = service.definition;
  const [typed, setTyped] = useState<TypedValues>({});
  const [asked, setAsked] = useState(false);
  const attempt = useAction<RustTrial, Record<string, unknown>>({
    mutationFn: (given) => perform<RustTrial>(action, "POST", `${rustAddress(service.id)}/try`, { inputs: given }),
  });
  const missing = new Set(lacking(inputs, typed).map(({ key }) => key));
  const { data, error } = attempt;
  const field = error instanceof ApiError ? error.field : null;
  const own = inputs.some(({ key }) => field === `inputs.${key}`);
  const problem = (key: string) => {
    if (asked && missing.has(key)) return t.reasons.required;
    return field === `inputs.${key}` ? messageOf(error) : null;
  };
  return (
    <section className="card stack" aria-label={texts.try}>
      <h2>{texts.try}</h2>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          setAsked(true);
          if (missing.size === 0 && !attempt.isPending) attempt.mutate(givenTo(inputs, typed));
        }}
      >
        {inputs.length > 0 && (
          <div className="service-line">
            {inputs.map((input) => (
              <ValueInput
                key={input.key}
                input={input}
                value={typed[input.key] ?? ""}
                error={problem(input.key)}
                onChange={(value) => {
                  setTyped((now) => ({ ...now, [input.key]: value }));
                  attempt.reset();
                }}
              />
            ))}
          </div>
        )}
        <div>
          <Button type="submit" primary data-continues busy={attempt.isPending}>
            {ownName(action.names)}
          </Button>
        </div>
        <div aria-live="polite" className="stack tight">
          {error && !own && <ErrorNote error={error} />}
          {data && <Result trial={data} outputs={outputs} />}
        </div>
      </form>
    </section>
  );
}

function ValueInput({
  input,
  value,
  error,
  onChange,
}: {
  input: RustField;
  value: string;
  error: string | null;
  onChange: (value: string) => void;
}) {
  const common = { label: named(input.labels), optional: !input.required, value, error, onChange };
  const empty = { value: "", label: t.common.notFilled };
  if (input.type === "yes_no") {
    const both = [
      { value: "true", label: t.common.yes },
      { value: "false", label: t.common.no },
    ];
    return <Select {...common} options={[empty, ...both]} />;
  }
  if (input.type === "choice") {
    const all = input.choices.map(({ key, labels }) => ({ value: key, label: named(labels) }));
    return <Select {...common} options={[empty, ...all]} />;
  }
  if (input.type === "date") return <TextInput {...common} type="date" max="9999-12-31" />;
  return <TextInput {...common} {...(isNumber(input) && { inputMode: "decimal" })} />;
}

function Result({ trial: { outputs: given, trouble, milliseconds }, outputs }: { trial: RustTrial; outputs: RustField[] }) {
  const time = t.rust.milliseconds(milliseconds);
  if (given === null) {
    const why = trouble && textOf(trouble as unknown as Reason);
    return (
      <p className="banner alert">
        {why || t.failures.invalid} · {time}
      </p>
    );
  }
  const told = outputs.flatMap((output) => {
    const value = given[output.key];
    return value === undefined ? [] : [`${named(output.labels)} ${shownValue(output, value)}`];
  });
  return <p className="banner good">{[...told, time].join(" · ")}</p>;
}

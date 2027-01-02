/** In the middle of a workflow: what a button of a step asks for before the record goes on. */
import { useId } from "react";
import type { WorkflowAsked } from "../../api/types/WorkflowAsked.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, LoadFailure, Loading, Select } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { CREATE } from "./actions.ts";
import { askable, movedAsked, newAsked } from "./asking.ts";
import { useServiceFields } from "./queries.ts";

export function Asking({
  asks,
  object,
  readOnly,
  problem,
  onChange,
}: {
  asks: WorkflowAsked[];
  /** Type of record that follows the workflow. */
  object: string;
  readOnly: boolean;
  /** Why the server refuses a part of it: « asks[1].field ». */
  problem: (path: string) => string | null;
  onChange: (asks: WorkflowAsked[]) => void;
}) {
  const texts = t.workflows.asking;
  const title = useId();
  const [fields] = useServiceFields(CREATE, [{ object }]);
  const known = askable(fields!.data ?? []);
  const set = (rank: number, more: Partial<WorkflowAsked>) =>
    onChange(asks.with(rank, { ...asks[rank]!, ...more }));
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{texts.title}</h2>
      <p className="muted">{texts.help}</p>
      {fields!.error ? (
        <LoadFailure error={fields!.error} retry={() => void fields!.refetch()} />
      ) : fields!.isPending ? (
        <Loading />
      ) : (
        asks.map(({ field, required, filled }, rank) => {
          const found = known.find(({ key }) => key === field);
          const name = found ? named(found.labels) : field || texts.number(rank + 1);
          const free = known.filter(
            ({ key }) => key === field || asks.every((one) => one.field !== key),
          );
          return (
            // A field that is still to be chosen has no identity of its own.
            // oxlint-disable-next-line react/no-array-index-key
            <fieldset key={rank} className="workflow-fill" aria-label={name} disabled={readOnly}>
              <Select
                label={texts.field}
                value={field}
                error={problem(`asks[${rank}].field`)}
                options={[
                  ...(field ? [] : [{ value: "", label: t.workflows.toChoose }]),
                  ...(field && !found ? [{ value: field, label: t.workflows.notThere }] : []),
                  ...free.map(({ key, labels }) => ({ value: key, label: named(labels) })),
                ]}
                onChange={(field) => set(rank, { field })}
              />
              <Select
                label={texts.required}
                value={String(required || (found?.required ?? false))}
                disabled={found?.required ?? false}
                {...(found?.required && { help: texts.always })}
                options={[
                  { value: "true", label: t.common.yes },
                  { value: "false", label: t.common.no },
                ]}
                onChange={(chosen) => set(rank, { required: chosen === "true" })}
              />
              <Select
                label={texts.filled}
                value={String(filled)}
                options={[
                  { value: "false", label: texts.empty },
                  { value: "true", label: texts.itsValue },
                ]}
                onChange={(chosen) => set(rank, { filled: chosen === "true" })}
              />
              {!readOnly && (
                <div className="row">
                  <Button
                    aria-label={`${t.arrange.up}${t.common.colon}${name}`}
                    idle={rank === 0}
                    onClick={() => onChange(movedAsked(asks, rank, -1))}
                  >
                    ↑
                  </Button>
                  <Button
                    aria-label={`${t.arrange.down}${t.common.colon}${name}`}
                    idle={rank === asks.length - 1}
                    onClick={() => onChange(movedAsked(asks, rank, 1))}
                  >
                    ↓
                  </Button>
                  <Button
                    aria-label={t.common.removeThis(name)}
                    onClick={() => onChange(asks.toSpliced(rank, 1))}
                  >
                    {t.common.remove}
                  </Button>
                </div>
              )}
            </fieldset>
          );
        })
      )}
      {problem("asks") && <p className="error">{problem("asks")}</p>}
      {!readOnly && asks.length < known.length && (
        <div>
          <Button onClick={() => onChange([...asks, newAsked()])}>
            <Icon name="plus" size={16} /> {texts.add}
          </Button>
        </div>
      )}
    </section>
  );
}

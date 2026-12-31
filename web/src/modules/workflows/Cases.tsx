/** A text that guards choose: the first one that is met, or what is written in no case. */
import { useId } from "react";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { TextCase } from "../../api/types/TextCase.ts";
import { t } from "../../i18n/index.ts";
import { Button, Labeled } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { GuardChoice, type GuardSubject } from "../guards/GuardChoice.tsx";
import type { RoundTrip } from "../guards/roundTrip.ts";
import { Composer, type Insertable } from "./Composer.tsx";

type Fill = Extract<PresetFill, { mode: "cases" }>;

export interface Guards {
  guards: GuardDetail[];
  trip: Omit<RoundTrip, "other">;
  also?: GuardSubject[];
}

export function Cases({
  fill,
  insertables,
  guards: { guards, trip, also },
  readOnly,
  problem,
  onChange,
  onLeave,
}: {
  fill: Fill;
  insertables: Insertable[];
  guards: Guards;
  readOnly: boolean;
  /** Of what is there: « .cases[0].guard ». */
  problem: (place: string) => string | null;
  onChange: (fill: Fill) => void;
  /** Goes to the page of a guard, for this case. */
  onLeave: (path: string, rank: number) => void;
}) {
  const texts = t.workflows.texts;
  const title = useId();
  const { cases, otherwise } = fill;
  const set = (rank: number, more: Partial<TextCase>) =>
    onChange({ ...fill, cases: cases.with(rank, { ...cases[rank]!, ...more }) });
  const common = { insertables, readOnly };
  return (
    <>
      {cases.map(({ guard, text }, rank) => (
        // Cases have no identity of their own.
        // oxlint-disable-next-line react/no-array-index-key
        <fieldset key={rank} className="workflow-case">
          <legend id={`${title}-${rank}`}>{texts.caseNumber(rank + 1)}</legend>
          <Labeled label={texts.if} error={problem(`.cases[${rank}].guard`)}>
            {(attributes) => (
              <div className="workflow-guard">
                <GuardChoice
                  control={{ ...attributes, "aria-labelledby": `${title}-${rank}` }}
                  value={guard || undefined}
                  guards={guards}
                  none={t.workflows.toChoose}
                  trip={trip}
                  {...(also && { also })}
                  onChange={(guard) => set(rank, { guard: guard ?? "" })}
                  onLeave={(path) => onLeave(path, rank)}
                />
              </div>
            )}
          </Labeled>
          <Composer
            {...common}
            label={texts.met}
            parts={text}
            problem={(part) => problem(`.cases[${rank}].text${part}`)}
            onChange={(text) => set(rank, { text })}
          />
          {!readOnly && cases.length > 1 && (
            <div>
              <Button
                aria-label={t.common.removeThis(texts.caseNumber(rank + 1))}
                onClick={() => onChange({ ...fill, cases: cases.toSpliced(rank, 1) })}
              >
                {texts.removeCase}
              </Button>
            </div>
          )}
        </fieldset>
      ))}
      {problem(".cases") && <p className="error">{problem(".cases")}</p>}
      {!readOnly && (
        <div>
          <Button onClick={() => onChange({ ...fill, cases: [...cases, { guard: "", text: [] }] })}>
            <Icon name="plus" size={16} /> {texts.addCase}
          </Button>
        </div>
      )}
      <div className="workflow-case">
        <Composer
          {...common}
          label={texts.otherwise}
          parts={otherwise}
          problem={(part) => problem(`.otherwise${part}`)}
          onChange={(otherwise) => onChange({ ...fill, otherwise })}
        />
      </div>
    </>
  );
}

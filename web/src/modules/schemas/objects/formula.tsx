/** How a field is filled in, in the property grid: by hand, or by a formula. */
import { useState } from "react";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import { ApiError } from "../../../api/error.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, Dialog } from "../../../ui/controls.tsx";
import { Composer } from "../formula/Composer.tsx";
import { type Filling, formulaOf, isFormula, isGathered, isNumbered, sourceOf } from "../formula/pieces.ts";
import { useFormulaChoices } from "../formula/queries.ts";
import { formulaText } from "../formula/text.ts";
import { NO_APPROVAL } from "./approval.ts";
import { errorsOf } from "./Grid.tsx";
import { numberingToSend } from "./numbering.tsx";
import { NO_ONE_ROW } from "./oneRow.ts";

/** In the words of the server. */
const FORMULA = "formula";

/** The lines that tell what is gathered, by the part of the formula that the server refuses. */
const PARTS: Record<string, string> = {
  "formula[0].from": "gathered_from",
  "formula[0].link": "gathered_from",
  "formula[0].guard": "gathered_guard",
  "formula[0].of": "gathered_of",
};

interface Draft extends Filling {
  type: FieldType;
  labels: Labels;
}

/** The line of the formula, and the window where it is made. */
export function useFormula({
  target,
  field,
  draft,
  change,
  locked,
}: {
  /** The table, in the schemas. */
  target: string;
  /** The field, if it is there already. */
  field: string | null;
  draft: Draft;
  change: (changes: Partial<Filling>) => void;
  locked: boolean;
}) {
  const [composing, setComposing] = useState(false);
  const calculated = isFormula(draft);
  const choices = useFormulaChoices(target, field, calculated).data;
  const { formula } = draft;
  const source = sourceOf(choices, draft);
  const asked = {
    [FORMULA]: ({ key, label, group }: Property): Property[] => [
      {
        key,
        label,
        group,
        type: "custom",
        render: ({ id, ...control }) => (
          <div id={id} className="objects-formula">
            {formula.length > 0 && <span>{formulaText(formula, choices)}</span>}
            {!locked && (
              <Button aria-describedby={control["aria-describedby"]} onClick={() => setComposing(true)}>
                {formula.length > 0 ? t.formulas.change : t.formulas.compose}
              </Button>
            )}
          </div>
        ),
      },
    ],
    // Asked when it is saved, with how many there are.
    "formula.known": (): Property[] => [],
    // Only those of the records that were chosen.
    gathered_guard: (asked: Property) => [among(asked, source?.guards)],
    gathered_of: (asked: Property) => [among(asked, source?.fields)],
  };
  return {
    asked,
    /** Whether a part of the formula is refused. */
    about: (error: unknown) =>
      calculated && error instanceof ApiError && error.field?.startsWith(FORMULA) === true,
    errorsOf(error: unknown, properties: Property[]): Record<string, string> {
      if (!this.about(error)) return errorsOf(error, properties);
      const part = isGathered(draft) ? (PARTS[(error as ApiError).field!] ?? "filled_by") : FORMULA;
      return { [part]: messageOf(error) };
    },
    composer: composing && (
      <Composer
        target={target}
        field={field}
        type={draft.type}
        name={named(draft.labels) || t.objects.newField}
        formula={formula}
        onUse={(formula) => {
          change({ formula });
          setComposing(false);
        }}
        onClose={() => setComposing(false)}
      />
    ),
  };
}

/** The choices that are still there. */
function among(asked: Property, those: { key: string }[] = []): Property {
  if (asked.type !== "choice") return asked;
  const keys = new Set(those.map(({ key }) => key));
  return { ...asked, choices: asked.choices.filter(({ value }) => keys.has(value)) };
}

/** What to send of it: nobody types the value, so nothing is asked of whoever would. */
export const asCalculated = (draft: Draft) =>
  isFormula(draft) || isNumbered(draft)
    ? {
        formula: formulaOf(draft),
        ...numberingToSend(draft),
        multiple: false,
        required: false,
        norm: null,
        minimum: null,
        maximum: null,
        ...NO_APPROVAL,
        only_one: NO_ONE_ROW.only_one,
        always_one: NO_ONE_ROW.always_one,
      }
    : { formula: [], numbered: false };

/** How many values typed by hand a formula would replace. `null`: nothing to confirm. */
export function replacedBy(error: unknown): number | null {
  const reason = error instanceof ApiError ? error.reason : null;
  return reason?.reason === "values_replaced" ? reason.count : null;
}

export const Replacing = ({
  count,
  busy,
  onConfirm,
  onClose,
}: {
  count: number;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) => (
  <Dialog title={t.formulas.replacing} onClose={onClose}>
    <p>{t.formulas.replaced(count)}</p>
    <div className="row">
      <Button primary busy={busy} onClick={onConfirm}>
        {t.formulas.replace}
      </Button>
      <Button onClick={onClose}>{t.common.cancel}</Button>
    </div>
  </Dialog>
);

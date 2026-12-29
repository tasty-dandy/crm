import { useState } from "react";
import { languagesOf } from "../../core/NameInputs.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import type { Control } from "../../property-grid/index.ts";
import { languageName } from "../../i18n/words.ts";
import { Button } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { type ChoiceRow, emptyRow } from "./choices.ts";

/** The choices of a property, each with its name in every open language. */
export function ChoicesInput({
  control,
  rows,
  onChange,
  error,
}: {
  /** What ties it to its label. */
  control: Control;
  rows: ChoiceRow[];
  onChange: (rows: ChoiceRow[]) => void;
  error: unknown;
}) {
  const [own, ...others] = languagesOf(useTenant().tenant);
  // The row just added, ready to be typed.
  const [added, setAdded] = useState<number | null>(null);
  function add(after: number) {
    const row = emptyRow();
    setAdded(row.id);
    onChange([...rows.slice(0, after + 1), row, ...rows.slice(after + 1)]);
  }
  const listProblem = problemOf(error, "options");
  return (
    <fieldset {...control}>
      <ul className="stack tight">
        {rows.map((row, index) => {
          const position = index + 1;
          const problem = [
            `options[${index}]`,
            `options[${index}].value`,
            ...[own, ...others].map((language) => `options[${index}].labels.${language}`),
          ]
            .map((field) => problemOf(error, field))
            .find(Boolean);
          return (
            <li key={row.id} className="choice-row">
              <div className="names">
                {[own, ...others].map((language) => (
                  <input
                    key={language}
                    aria-label={
                      others.length > 0
                        ? t.common.inLanguage(t.schemas.choice(position), languageName(language))
                        : t.schemas.choice(position)
                    }
                    aria-invalid={problem ? true : undefined}
                    placeholder={others.length > 0 ? languageName(language) : undefined}
                    // Rows left empty are ignored, but there must be a choice.
                    required={rows.length === 1 && language === own}
                    // oxlint-disable-next-line jsx-a11y/no-autofocus -- asked by the button pressed
                    autoFocus={row.id === added && language === own}
                    value={row.labels[language] ?? ""}
                    onChange={(event) => {
                      const labels = { ...row.labels, [language]: event.target.value };
                      onChange(rows.map((other) => (other === row ? { ...row, labels } : other)));
                    }}
                    onKeyDown={(event) => {
                      // Not while composing a character.
                      if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
                      event.preventDefault();
                      add(index);
                    }}
                  />
                ))}
                {problem && <span className="error">{problem}</span>}
              </div>
              {rows.length > 1 && (
                <Button
                  aria-label={t.schemas.removeChoice(position)}
                  onClick={() => onChange(rows.filter((other) => other !== row))}
                >
                  {t.common.remove}
                </Button>
              )}
            </li>
          );
        })}
      </ul>
      <div>
        <Button onClick={() => add(rows.length - 1)}>
          <Icon name="plus" />
          {t.schemas.addChoice}
        </Button>
      </div>
      {listProblem && <span className="error">{listProblem}</span>}
    </fieldset>
  );
}

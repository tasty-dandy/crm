import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Icon } from "../../ui/Icon.tsx";
import { type DrawingProps, Nothing } from "./drawing.tsx";

/** Where a record is, step by step. It changes nothing: a step only opens a tab. */
export function Rail({ widget, data, open }: DrawingProps) {
  if (data.type !== "steps" || data.steps.length === 0) return <Nothing />;
  const { steps } = data;
  return (
    <ol className="path rail" aria-label={named(widget.labels)}>
      {steps.map(({ key, labels, state }, index) => {
        const tab = state === "later" ? undefined : widget.tabs[key];
        const content = (
          <>
            {state === "done" && <Icon name="check" />}
            <span className={state === "done" ? "visually-hidden" : undefined}>{index + 1}</span>{" "}
            <span>{named(labels)}</span>
            <span className="visually-hidden">{t.widgets.states[state]}</span>
          </>
        );
        return (
          <li
            key={key}
            className={state === "done" ? "done" : undefined}
            aria-current={state === "now" ? "step" : undefined}
          >
            {tab === undefined ? (
              content
            ) : (
              <button type="button" onClick={() => open(tab)}>
                {content}
              </button>
            )}
          </li>
        );
      })}
    </ol>
  );
}

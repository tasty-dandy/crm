/** The same as the chart, one box after the other. */
import { t } from "../../../i18n/index.ts";
import type { Spot, Subject } from "./draft.ts";
import { OUTCOMES, strays, unsureOf } from "./graph.ts";
import { boxText, detailText, type Names, wayText } from "./words.ts";

export function BoxList({
  names,
  start,
  subject,
  refused,
  onOpen,
}: {
  names: Names;
  start: [string, string];
  subject: Subject;
  refused: Spot | null;
  onOpen: (subject: Subject) => void;
}) {
  const texts = t.automations;
  const alone = strays(names.boxes);
  const [when, condition] = start;
  return (
    <div className="box-list">
      <button
        type="button"
        className="chart-box chart-start"
        aria-pressed={subject.type === "automation"}
        onClick={() => onOpen({ type: "automation" })}
      >
        <strong>{when}</strong>
        {condition && <span>{condition}</span>}
      </button>
      <ol aria-label={texts.boxes}>
        {names.boxes.map((box) => {
          const name = boxText(names, box.key);
          const isRefused = refused?.box === box.key;
          const chosen = subject.type === "box" && subject.box === box.key;
          const remarks = [
            ...(alone.includes(box.key) ? [texts.stray] : []),
            ...unsureOf(names.boxes, box).map((key) => texts.unsure(boxText(names, key))),
          ];
          return (
            <li key={box.key} className={chosen ? "chosen" : undefined}>
              <button
                type="button"
                className={`chart-box${isRefused && !refused.outcome ? " refused" : ""}`}
                aria-pressed={chosen}
                onClick={() => onOpen({ type: "box", box: box.key, outcome: null })}
              >
                <strong>{name}</strong>
                <span>{detailText(names, box)}</span>
              </button>
              <ul aria-label={texts.next}>
                {OUTCOMES.map((outcome) => {
                  const wrong = isRefused && refused.outcome === outcome;
                  return (
                    <li key={outcome}>
                      <button
                        type="button"
                        className={`chart-way${wrong ? " refused" : ""}`}
                        aria-pressed={chosen && subject.outcome === outcome}
                        onClick={() => onOpen({ type: "box", box: box.key, outcome })}
                      >
                        <span className={`chart-dot ${outcome}`} aria-hidden="true" />
                        {wayText(names, outcome, box[outcome])}
                        {outcome === "failed" && !box.failed && (
                          <span className="chart-warning">{texts.nobody}</span>
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
              {remarks.map((remark) => (
                <p key={remark} className="chart-warning">
                  {remark}
                </p>
              ))}
            </li>
          );
        })}
      </ol>
    </div>
  );
}

/** What nothing refuses, but that someone may want to change. */
export function Remarks({ names, onOpen }: { names: Names; onOpen: (subject: Subject) => void }) {
  const texts = t.automations;
  const { boxes } = names;
  const alone = strays(boxes);
  const silent = boxes.filter(({ failed }) => !failed);
  const all = [
    ...alone.map((key) => ({ key: `${key} stray`, box: key, text: texts.refusedAt(boxText(names, key), texts.stray) })),
    ...boxes.flatMap((box) =>
      unsureOf(boxes, box).map((used) => ({
        key: `${box.key} ${used}`,
        box: box.key,
        text: texts.refusedAt(boxText(names, box.key), texts.unsure(boxText(names, used))),
      })),
    ),
  ];
  if (all.length === 0 && silent.length === 0) return null;
  return (
    <section className="card stack tight" aria-label={texts.remarks}>
      <h2>{texts.remarks}</h2>
      <ul className="chart-remarks">
        {all.map(({ key, box, text }) => (
          <li key={key}>
            <button type="button" className="chart-way" onClick={() => onOpen({ type: "box", box, outcome: null })}>
              {text}
            </button>
          </li>
        ))}
        {silent.length > 0 && (
          <li>{texts.nobodyOn(silent.map(({ key }) => boxText(names, key)).join(", "))}</li>
        )}
      </ul>
    </section>
  );
}

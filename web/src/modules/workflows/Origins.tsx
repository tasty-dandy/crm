/** For an event of the company: which record follows the workflow, by type of who sends it. */
import { useId } from "react";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Select } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { FOLLOWED, objectText } from "./actions.ts";
import type { DraftStart } from "./draft.ts";
import { linksTo, originsLeft, refusalOf } from "./origins.ts";

export function Origins({
  follows,
  object,
  objects,
  help,
  problem,
  onChange,
}: {
  follows: DraftStart["follows"];
  /** Type of record that follows the workflow. */
  object: string;
  objects: WidgetObject[];
  /** What happens from anywhere else. */
  help: string;
  /** Why the server refuses what a type of record leads to. */
  problem: (from: string) => string | null;
  onChange: (follows: DraftStart["follows"]) => void;
}) {
  const texts = t.workflows.origins;
  const title = useId();
  const left = originsLeft(objects, { follows }, object);
  const others = Object.keys(follows).filter((from) => from !== object);
  const without = (from: string) => {
    const { [from]: _, ...left } = follows;
    return left;
  };
  return (
    <fieldset className="stack tight" aria-labelledby={title}>
      <strong id={title}>{texts.title}</strong>
      {[object, ...others].map((from) => {
        const itself = from === object;
        const links = linksTo(objects, from, object);
        const chosen = follows[from] ?? FOLLOWED;
        const name = objectText(objects, from);
        if (itself && links.length === 0) {
          return <p key={from}>{texts.itsOwn(name)}</p>;
        }
        const refused = refusalOf(links, chosen);
        const gone = chosen !== FOLLOWED && !links.some(({ key }) => key === chosen);
        return (
          <div key={from} className="workflow-origin">
            <Select
              label={texts.sentFrom(name)}
              value={chosen}
              error={(refused && textOf(refused)) ?? problem(from)}
              options={[
                ...(itself ? [{ value: FOLLOWED, label: texts.itself }] : []),
                ...(gone ? [{ value: chosen, label: t.workflows.notThere }] : []),
                ...links.map(({ key, labels, many }) => ({
                  value: key,
                  label: many ? texts.several(named(labels)) : texts.linked(named(labels)),
                })),
              ]}
              onChange={(place) =>
                onChange(
                  itself && place === FOLLOWED ? without(from) : { ...follows, [from]: place },
                )
              }
            />
            {!itself && (
              <Button
                aria-label={t.common.removeThis(texts.sentFrom(name))}
                onClick={() => onChange(without(from))}
              >
                {t.common.remove}
              </Button>
            )}
          </div>
        );
      })}
      {left.length > 0 && (
        <div className="row">
          {left.map((from) => (
            <Button
              key={from}
              onClick={() =>
                onChange({ ...follows, [from]: linksTo(objects, from, object)[0]!.key })
              }
            >
              <Icon name="plus" size={16} /> {texts.sentFrom(objectText(objects, from))}
            </Button>
          ))}
        </div>
      )}
      <p className="muted">{help}</p>
    </fieldset>
  );
}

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
  followed = object,
  objects,
  help,
  labelledBy,
  problem,
  onChange,
}: {
  follows: DraftStart["follows"];
  /** Type of record that is shown first: most often, the one that follows the workflow. */
  object: string;
  /** Type of record that follows the workflow. When it is another one, the event only comes from
   * `object`. */
  followed?: string;
  objects: WidgetObject[];
  /** What happens from anywhere else. */
  help: string;
  /** Id of the title that it already has there. */
  labelledBy?: string;
  /** Why the server refuses what a type of record leads to. */
  problem: (from: string) => string | null;
  onChange: (follows: DraftStart["follows"]) => void;
}) {
  const texts = t.workflows.origins;
  const title = useId();
  const only = object !== followed;
  const left = only ? [] : originsLeft(objects, { follows }, followed);
  const others = Object.keys(follows).filter((from) => from !== object);
  const without = (from: string) => {
    const { [from]: _, ...left } = follows;
    return left;
  };
  return (
    <fieldset className="stack tight" aria-labelledby={labelledBy ?? title}>
      {!labelledBy && <strong id={title}>{texts.title}</strong>}
      {[object, ...others].map((from) => {
        const itself = from === followed;
        const links = linksTo(objects, from, followed);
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
              label={only ? t.workflows.arriving.fromIt(name) : texts.sentFrom(name)}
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
            {!itself && !only && (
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
                onChange({ ...follows, [from]: linksTo(objects, from, followed)[0]!.key })
              }
            >
              <Icon name="plus" size={16} /> {texts.sentFrom(objectText(objects, from))}
            </Button>
          ))}
        </div>
      )}
      {!only && <p className="muted">{help}</p>}
    </fieldset>
  );
}

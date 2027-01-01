import { type Ref, useMemo, useState } from "react";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { WebhookShape } from "../../api/types/WebhookShape.ts";
import { t } from "../../i18n/index.ts";
import { Button, Dialog } from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { type Marks, markField, markModel, nameOf, type Section, sectionsOf, sharedWith } from "./structure.ts";

/** « date et heure », « texte ou nombre (liste) ». */
function typeOf({ kinds, format, wraps, nullable }: WebhookShape): string {
  const texts = t.webhooks;
  const formats: Partial<Record<string, string>> = texts.formats;
  const names = kinds.map((kind) => (kind === "text" && format && formats[format]) || texts.kinds[kind]);
  const what = names.length ? names.join(texts.or) : texts.unsaid;
  const held = wraps.map((wrap) => ` (${texts.wraps[wrap]})`).join("");
  return `${what}${held}${nullable ? texts.orEmpty : ""}`;
}

interface Props {
  contract: WebhookContract;
  method: string;
  marks: Marks;
  onMarks: (marks: Marks) => void;
  /** Where to go for whoever chose the method. */
  heading: Ref<HTMLHeadingElement>;
}

/** What a method sends, and what is about people in it. */
export function Structure({ contract, method, marks, onMarks, heading }: Props) {
  const texts = t.webhooks;
  const sections = useMemo(() => sectionsOf(contract, method), [contract, method]);
  const shared = useMemo(() => sharedWith(contract, method), [contract, method]);
  const names = useMemo(
    () => new Map(contract.models.map(({ key, name }) => [key, name ?? nameOf(key)])),
    [contract],
  );
  /** The model whose mark goes away with those of its properties. */
  const [clearing, setClearing] = useState<Section | null>(null);
  const { documentation, body } = contract.methods.find(({ name }) => name === method)!;
  const mark = (section: Section, marked: boolean) => {
    const { key } = section.model;
    if (!marked && marks[key]?.length) setClearing(section);
    else onMarks(markModel(marks, key, marked));
  };
  const repeated = sections.filter(({ model: { key } }) => marks[key] && shared.has(key));
  return (
    <section className="stack tight">
      <div>
        <h3 ref={heading} tabIndex={-1}>
          {texts.structure(method)}
        </h3>
        {documentation && <p className="muted webhook-words">{texts.quoted(documentation)}</p>}
      </div>
      {!sections.length && (
        <p className="muted">{body ? texts.onlyOne(typeOf(body)) : texts.noBody}</p>
      )}
      {sections.length > 0 && (
        <table className="webhook-structure">
          <thead className="visually-hidden">
            <tr>
              <th scope="col">{texts.property}</th>
              <th scope="col">{t.common.type}</th>
              <th scope="col">{t.common.required}</th>
              <th scope="col">{texts.personal}</th>
            </tr>
          </thead>
          {sections.map((section) => (
            <ModelRows
              key={section.model.key}
              section={section}
              marks={marks}
              names={names}
              onModel={(marked) => mark(section, marked)}
              onField={(field, marked) => onMarks(markField(marks, section.model.key, field, marked))}
            />
          ))}
        </table>
      )}
      {repeated.map(({ model: { key } }) => (
        <p key={key} className="muted">
          {texts.shared(names.get(key)!, list(shared.get(key)!))}
        </p>
      ))}
      {clearing && (
        <Dialog title={texts.clearing(titleOf(clearing))} onClose={() => setClearing(null)}>
          <p>{texts.clears(marks[clearing.model.key]!.length)}</p>
          <ul className="steps">
            {marks[clearing.model.key]!.map((field) => (
              <li key={field}>
                <code>{field}</code>
              </li>
            ))}
          </ul>
          <div className="row">
            <Button onClick={() => setClearing(null)}>{t.common.cancel}</Button>
            <Button
              primary
              onClick={() => {
                onMarks(markModel(marks, clearing.model.key, false));
                setClearing(null);
              }}
            >
              {texts.clear}
            </Button>
          </div>
        </Dialog>
      )}
    </section>
  );
}

/** « Modèle Ligne (liste) ». Without a name, where it is. */
function titleOf({ model, path, list: many }: Section): string {
  const texts = t.webhooks;
  const place = path.replace(/^(\[ \]|\{ \})+\.?/, "");
  const name = model.name ? texts.model(model.name) : place ? texts.object(place) : texts.message;
  return many ? `${name} (${texts.wraps.list})` : name;
}

function ModelRows({
  section,
  marks,
  names,
  onModel,
  onField,
}: {
  section: Section;
  marks: Marks;
  names: Map<string, string>;
  onModel: (marked: boolean) => void;
  onField: (field: string, marked: boolean) => void;
}) {
  const texts = t.webhooks;
  const { model, path, required, choice, rows, also } = section;
  const marked = marks[model.key];
  const title = titleOf(section);
  const about = (row: { documentation: string | null }) =>
    row.documentation && <span className="muted webhook-words">{row.documentation}</span>;
  return (
    <tbody>
      <tr className="webhook-model">
        <th scope="rowgroup" colSpan={2}>
          <span className="lines">
            <span>
              {title}
              {path && model.name && (
                <>
                  {" "}
                  <code className="muted">{path}</code>
                </>
              )}
            </span>
            {about(model)}
            {choice && <span className="muted">{texts.choice}</span>}
            {also.length > 0 && (
              <span className="muted">{texts.also(list(also.map((key) => names.get(key)!)))}</span>
            )}
            {marked && !marked.length && <span className="webhook-whole">{texts.whole}</span>}
          </span>
        </th>
        <td className="muted">{required !== null && (required ? texts.required : texts.optional)}</td>
        <td>
          <Personal what={title} marked={Boolean(marked)} onChange={onModel} />
        </td>
      </tr>
      {rows.map(({ path: place, field, required: needed, same }) => (
        <tr key={field.key}>
          <th scope="row">
            <span className="lines">
              <code>{place}</code>
              {about(field)}
            </span>
          </th>
          <td>
            {same.length && !field.shape.kinds.some((kind) => kind !== "object")
              ? texts.same(list(same.map((key) => names.get(key)!)), field.shape.wraps.includes("list"))
              : typeOf(field.shape)}
          </td>
          <td className="muted">{needed ? texts.required : texts.optional}</td>
          <td>
            <Personal
              what={place}
              marked={Boolean(marked?.includes(field.key))}
              onChange={(now) => onField(field.key, now)}
            />
          </td>
        </tr>
      ))}
    </tbody>
  );
}

function Personal({
  what,
  marked,
  onChange,
}: {
  what: string;
  marked: boolean;
  onChange: (marked: boolean) => void;
}) {
  return (
    <label className={`webhook-personal${marked ? " marked" : ""}`}>
      <input
        type="checkbox"
        checked={marked}
        aria-label={t.webhooks.isPersonal(what)}
        onChange={(event) => onChange(event.target.checked)}
      />
      {t.webhooks.personal}
    </label>
  );
}

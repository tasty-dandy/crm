/** What a method of another program asks for, and what it answers, field by field. */
import { useMemo } from "react";
import type { ContractModel } from "../../../api/types/ContractModel.ts";
import type { ContractShape } from "../../../api/types/ContractShape.ts";
import type { ExternalMethodView } from "../../../api/types/ExternalMethodView.ts";
import { t } from "../../../i18n/index.ts";
import { LoadFailure, Loading } from "../../../ui/controls.tsx";
import { list } from "../../../ui/format.ts";
import { titleOf } from "../../webhooks/Structure.tsx";
import { nameOf, sectionsIn, typeOf } from "../../webhooks/structure.ts";
import { useExternalMethod } from "./queries.ts";

interface Line {
  key: string;
  name: string;
  type: string;
  required: boolean;
  words: string | null;
}

interface Part {
  key: string;
  title: string;
  words: string | null;
  lines: Line[];
}

/** One part for each object: one can contain itself. */
function partsOf(models: ContractModel[], shape: ContractShape): Part[] {
  const texts = t.webhooks;
  const names = new Map(models.map(({ key, name }) => [key, name ?? nameOf(key)]));
  return sectionsIn(models, shape).map((section) => ({
    key: section.model.key,
    title: section.model.name || section.path ? titleOf(section) : "",
    words:
      [
        section.model.documentation,
        section.choice && texts.choice,
        section.also.length > 0 && texts.also(list(section.also.map((key) => names.get(key)!))),
      ]
        .filter(Boolean)
        .join("\n") || null,
    lines: section.rows.map(({ path, field, required, same }) => ({
      key: field.key,
      name: path,
      type:
        same.length > 0 && !field.shape.kinds.some((kind) => kind !== "object")
          ? texts.same(list(same.map((key) => names.get(key)!)), field.shape.wraps.includes("list"))
          : typeOf(field.shape),
      required,
      words: field.documentation,
    })),
  }));
}

/** What a method asks for, each thing where it goes, then its body. */
export function Asked({ view: { method, models } }: { view: ExternalMethodView }) {
  const texts = t.contracts;
  const { body } = method;
  const places = (["path", "query", "header"] as const)
    .map((place) => ({
      key: place,
      title: texts.places[place],
      words: null,
      lines: method.parameters
        .filter((one) => one.place === place)
        .map(({ name, required, documentation, shape }) => ({
          key: name,
          name,
          type: typeOf(shape),
          required,
          words: documentation,
        })),
    }))
    .filter(({ lines }) => lines.length > 0);
  const inBody = useMemo(() => (body?.shape ? partsOf(models, body.shape) : []), [models, body]);
  return (
    <>
      {places.length === 0 && !body && <p className="muted">{texts.asksNothing}</p>}
      {places.length > 0 && <Parts parts={places} name={texts.parameters} />}
      {body && (
        <>
          <h4>{body.required ? texts.body : texts.optionalBody}</h4>
          {body.writing === "other" ? (
            <p className="muted">{texts.otherBody(body.media)}</p>
          ) : inBody.length > 0 ? (
            <Parts parts={inBody} name={texts.body} />
          ) : (
            <p className="muted">{body.shape ? typeOf(body.shape) : texts.bodyUnsaid}</p>
          )}
        </>
      )}
    </>
  );
}

export function Answered({ view: { method, models } }: { view: ExternalMethodView }) {
  const texts = t.contracts;
  const { answer } = method;
  const parts = useMemo(() => (answer?.shape ? partsOf(models, answer.shape) : []), [models, answer]);
  return (
    <>
      {answer?.documentation && <p className="muted contract-words">{answer.documentation}</p>}
      {parts.length > 0 ? (
        <Parts parts={parts} name={texts.answers} />
      ) : (
        <p className="muted">{answer?.shape ? typeOf(answer.shape) : texts.answerUnsaid}</p>
      )}
    </>
  );
}

/** Both, under a method that someone opened. */
export function Exchange({ contract, method, version }: { contract: string; method: string; version: string }) {
  const texts = t.contracts;
  const { data, error, refetch } = useExternalMethod(contract, method, version);
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const { documentation, summary, site } = data.method;
  return (
    <div className="contract-exchange stack">
      {documentation && documentation !== summary && (
        <p className="muted contract-words">{documentation}</p>
      )}
      {site && <p className="muted">{texts.otherSite(site)}</p>}
      <section aria-label={texts.asks} className="stack tight">
        <h3>{texts.asks}</h3>
        <Asked view={data} />
      </section>
      <section aria-label={texts.answers} className="stack tight">
        <h3>{texts.answers}</h3>
        <Answered view={data} />
      </section>
    </div>
  );
}

function Parts({ parts, name }: { parts: Part[]; name: string }) {
  return (
    <table className="contract-parts" aria-label={name}>
      <thead className="visually-hidden">
        <tr>
          <th scope="col">{t.webhooks.property}</th>
          <th scope="col">{t.common.type}</th>
          <th scope="col">{t.common.required}</th>
        </tr>
      </thead>
      {parts.map(({ key, title, words, lines }) => (
        <tbody key={key}>
          {(title || words) && (
            <tr className="contract-part">
              <th scope="rowgroup" colSpan={3}>
                <span className="lines">
                  {title && <span>{title}</span>}
                  {words && <span className="muted contract-words">{words}</span>}
                </span>
              </th>
            </tr>
          )}
          {lines.map((line) => (
            <tr key={line.key}>
              <th scope="row">
                <span className="lines">
                  <code>{line.name}</code>
                  {line.words && <span className="muted contract-words">{line.words}</span>}
                </span>
              </th>
              <td>{line.type}</td>
              <td className="muted">{line.required ? t.webhooks.required : t.webhooks.optional}</td>
            </tr>
          ))}
        </tbody>
      ))}
    </table>
  );
}

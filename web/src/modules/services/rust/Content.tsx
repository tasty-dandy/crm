/** What the file of a service in Rust tells of it: nobody types any of it. */
import type { RustContent } from "../../../api/types/RustContent.ts";
import type { RustField } from "../../../api/types/RustField.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";

export function Content({ content }: { content: RustContent }) {
  const texts = t.rust;
  const about = named(content.description);
  return (
    <section className="card stack" aria-label={texts.told}>
      <div className="stack tight">
        {about && <p>{about}</p>}
        <p className="muted">{texts.told}</p>
      </div>
      <div className="service-sides">
        <Fields title={texts.takes} none={texts.takesNothing} fields={content.inputs} takes />
        <Fields title={texts.gives} none={texts.givesNothing} fields={content.outputs} />
      </div>
      {content.refusals.length > 0 && (
        <div className="stack tight">
          <h3>{texts.refuses}</h3>
          <ul className="bullets">
            {content.refusals.map(({ key, labels }) => (
              <li key={key}>{named(labels)}</li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

function Fields({ title, none, fields, takes }: { title: string; none: string; fields: RustField[]; takes?: boolean }) {
  const texts = t.rust;
  return (
    <div className="stack tight">
      <h3>{title}</h3>
      {fields.length === 0 ? (
        <p className="muted">{none}</p>
      ) : (
        <dl className="details" aria-label={title}>
          {fields.map(({ key, labels, type, required, choices }) => (
            <div key={key}>
              <dt>{named(labels)}</dt>
              <dd>
                {texts.types[type]}
                {choices.length > 0 && ` : ${choices.map((one) => named(one.labels)).join(", ")}`}
                {takes && !required && <span className="muted"> · {texts.optional}</span>}
              </dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  );
}

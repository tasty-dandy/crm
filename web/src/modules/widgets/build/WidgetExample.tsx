/** What a form looks like, drawn as it will be, with made-up data. */
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetView } from "../../../api/types/WidgetView.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { ButtonLook } from "../../buttons/WidgetButton.tsx";
import { COMPONENTS } from "../components.tsx";
import { FormFrame } from "../forms/FormFrame.tsx";
import { WithCode } from "../forms/FormDrawing.tsx";
import { sampleOf, sampleTitle } from "./samples.ts";

const nowhere = () => {};
/** Nothing is opened, and no outside service is called for an example. */
const refuse = () => Promise.resolve(null);

export function WidgetExample({ component }: { component: WidgetComponent }) {
  const { key, form, names } = component;
  const name = (!form && sampleTitle(component)) || named(names);
  const data = sampleOf(component);
  const Drawing = COMPONENTS[key];
  const widget: WidgetView = {
    key: "example",
    labels: { en: name },
    component: key,
    form: form?.id ?? null,
    object: "",
    guard: null,
    opens: false,
    adds: null,
    size: "medium",
    tabs: {},
  };
  return (
    <figure className="stack tight building-example" aria-label={t.building.example.label}>
      {data.type === "button" ? (
        // It has no frame of its own.
        <section className="card widget">
          <div className="widget-button">
            <ButtonLook name={name} />
          </div>
        </section>
      ) : (
        <section className={`card widget widget-${form ? "form" : key}`}>
          <h2>{name}</h2>
          {form && data.type === "rows" ? (
            <WithCode key={form.id} form={form.id}>
              {(code) => <FormFrame name={name} code={code} data={data} ask={refuse} />}
            </WithCode>
          ) : (
            Drawing && <Drawing widget={widget} data={data} open={nowhere} />
          )}
        </section>
      )}
      <figcaption className="muted">{t.building.example.note}</figcaption>
    </figure>
  );
}

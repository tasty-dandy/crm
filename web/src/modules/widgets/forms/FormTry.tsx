/** What a form draws while someone writes it, with records of the copy that this person sees. */
import { useState } from "react";
import type { FormPlace } from "../../../api/types/FormPlace.ts";
import type { FormPreview } from "../../../api/types/FormPreview.ts";
import type { FormRight } from "../../../api/types/FormRight.ts";
import type { Service } from "../../../api/types/Service.ts";
import type { ServiceTrial } from "../../../api/types/ServiceTrial.ts";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf, textOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import { fullName, serviceAddress, useServiceList } from "../../services/queries.ts";
import { choicesFor } from "./draft.ts";
import { type Asked, FormFrame } from "./FormFrame.tsx";
import { readPosition } from "./position.ts";

interface Props {
  name: string;
  places: FormPlace[];
  objects: WidgetObject[];
  object: WidgetObject;
  /** Key of what is in each place. */
  plugged: Record<string, string>;
  onObject: (object: string) => void;
  onPlug: (place: string, information: string) => void;
  rights: FormRight[];
  /** The outside services that it ticked. */
  services: Service[];
  /** `null` while something is missing or wrong. */
  shown: FormPreview | null;
  /** Why nothing is shown. */
  why: string | null;
}

/** Inside a sentence. */
const said = (right: FormRight) => {
  const name = t.forms.rightNames[right];
  return name.charAt(0).toLocaleLowerCase() + name.slice(1);
};

export function FormTry(props: Props) {
  const { name, places, objects, object, plugged, onObject, onPlug, rights, services, shown, why } =
    props;
  const { perform } = useTenant();
  const list = useServiceList();
  const [told, setTold] = useState<{ text: string; refused: boolean } | null>(null);
  const data = shown?.data.type === "rows" ? shown.data : null;

  async function ask(asked: Asked): Promise<unknown> {
    if (asked.action === "call") {
      const service = services.find((one) => fullName(one) === asked.service);
      if (!service) {
        setTold({ text: t.forms.refused(t.services.calling(asked.service)), refused: true });
        return null;
      }
      try {
        const address = `${serviceAddress(service.id)}/try`;
        // As whoever fills in this form would call it.
        const { trouble, unread, example, results } = await perform<ServiceTrial>(list.data!.try_out, "POST", address, {
          inputs: asked.inputs,
          call: true,
        });
        const failure = (trouble ?? unread)?.failure;
        const text = failure && textOf(failure);
        setTold(
          text
            ? { text, refused: true }
            : { text: t.services.called(named(service.labels), example), refused: false },
        );
        return failure ? null : results;
      } catch (error) {
        setTold({ text: messageOf(error), refused: true });
        return null;
      }
    }
    const { action } = asked;
    if (!rights.includes(action)) {
      setTold({ text: t.forms.refused(said(action)), refused: true });
      return null;
    }
    if (action !== "position") {
      setTold({ text: t.forms.allowed(said(action)), refused: false });
      return true;
    }
    return readPosition().catch(() => {
      setTold({ text: t.forms.noPosition, refused: true });
      return null;
    });
  }

  return (
    <section className="stack tight" aria-label={t.forms.preview}>
      <h2 className="muted form-heading">{t.forms.preview}</h2>
      <div className="form-try">
        <label>
          {t.forms.previewObject}
          <select value={object.object} onChange={({ target }) => onObject(target.value)}>
            {objects.map((one) => (
              <option key={one.object} value={one.object}>
                {named(one.names)}
              </option>
            ))}
          </select>
        </label>
        {places.map((place) => (
          <label key={place.key}>
            {named(place.labels) || place.key}
            <select
              value={plugged[place.key] ?? ""}
              onChange={({ target }) => onPlug(place.key, target.value)}
            >
              {(!place.required || !plugged[place.key]) && (
                <option value="">{t.arrange.nothing}</option>
              )}
              {choicesFor(place, object.information).map(({ key, labels }) => (
                <option key={key} value={key}>
                  {named(labels)}
                </option>
              ))}
            </select>
          </label>
        ))}
      </div>
      <div className="card stack tight">
        <h2>{name}</h2>
        {why ? (
          <p className="muted">{why}</p>
        ) : (
          shown &&
          data && <FormFrame name={name} code={shown.code} data={data} ask={ask} detailed />
        )}
        <div aria-live="polite">
          {told && <p className={told.refused ? "error" : "muted"}>{told.text}</p>}
        </div>
      </div>
    </section>
  );
}

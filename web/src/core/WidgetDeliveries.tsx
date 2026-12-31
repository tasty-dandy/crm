import type { DeliveredWidget } from "../api/types/DeliveredWidget.ts";
import type { WidgetDelivery } from "../api/types/WidgetDelivery.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { enumeration } from "../i18n/words.ts";

/** The widgets that the modules bring to the production, before it is done. */
export function WidgetDeliveries({ deliveries }: { deliveries: WidgetDelivery[] }) {
  const texts = t.building;
  if (deliveries.length === 0) return null;
  const toPlace = deliveries.some(({ added }) => added.some(({ screens }) => screens.length === 0));
  return (
    <section className="card stack">
      <h2>{texts.arriving}</h2>
      {deliveries.map(({ labels, added, corrected }) => (
        // Two modules cannot have the same name.
        <div key={named(labels)} className="stack tight">
          {added.length > 0 && (
            <>
              <p>{texts.arrives(named(labels), added.length)}</p>
              <ul className="deliveries">
                <Part
                  title={texts.alreadyPlaced}
                  widgets={added.filter(({ screens }) => screens.length > 0)}
                />
                <Part
                  title={texts.toPlace}
                  widgets={added.filter(({ screens }) => screens.length === 0)}
                />
              </ul>
            </>
          )}
          {corrected.length > 0 && (
            <>
              <p>{texts.corrects(named(labels), corrected.length)}</p>
              <ul className="deliveries">
                {corrected.map((widget) => (
                  <li key={told(widget)}>{told(widget)}</li>
                ))}
              </ul>
            </>
          )}
        </div>
      ))}
      {toPlace && <p className="muted">{texts.toPlaceHelp}</p>}
    </section>
  );
}

function Part({ title, widgets }: { title: string; widgets: DeliveredWidget[] }) {
  if (widgets.length === 0) return null;
  return (
    <li>
      <strong>{title}</strong>
      <ul>
        {widgets.map((widget, index) => (
          // Two of them can have the same name.
          // oxlint-disable-next-line react/no-array-index-key
          <li key={index}>{told(widget)}</li>
        ))}
      </ul>
    </li>
  );
}

const told = ({ labels, screens }: DeliveredWidget) =>
  screens.length > 0
    ? t.building.on(named(labels), enumeration(screens.map(named)))
    : named(labels);

import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";
import type { WidgetSize } from "../../api/types/WidgetSize.ts";
import { languagesOf } from "../../core/languages.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ButtonLook } from "../buttons/WidgetButton.tsx";
import { type Start, usePreview } from "./arrange/queries.ts";
import { problemsOf, type Settings } from "./definition.ts";
import type { Shown } from "./queries.ts";
import { type Arranging, ArrangingProvider, ColumnsButton, Title } from "./Arranging.tsx";
import { WidgetCard } from "./Screen.tsx";

interface Props {
  settings: Settings;
  component: WidgetComponent;
  /** What it is called until it has a name. */
  name: string;
  /** `null`: there is no record to show it with. */
  shown: Shown | Start | null;
  /** From this record to those of the widget. */
  place: { path: string[]; from?: string };
  size?: WidgetSize;
  /** What can be changed right here. Otherwise, it is only there to be seen. */
  arranging?: Arranging | null;
}

const nowhere = () => {};

/** What a widget would show, saved or not. */
export function WidgetPreview({ arranging = null, ...props }: Props) {
  return (
    <ArrangingProvider value={arranging}>
      <Preview {...props} arranged={arranging !== null} />
    </ArrangingProvider>
  );
}

function Preview({
  settings,
  component,
  name,
  shown,
  place,
  size = "medium",
  arranged,
}: Omit<Props, "arranging"> & { arranged: boolean }) {
  const { tenant } = useTenant();
  const [own] = languagesOf(tenant);
  const { labels, object, definition } = settings;
  const { path, from } = place;
  const missing = Object.keys(problemsOf(settings, component, own)).some(
    // Without a title, it shows the same things.
    (problem) => problem.startsWith("definition"),
  );
  const draft = { component: component.key, object, definition, path, ...(from && { from }) };
  const read = usePreview(shown, missing ? null : draft);
  if (component.reading === "button" && (missing || !shown)) {
    // All that it shows is there already.
    return (
      <div inert className="widget-button">
        <ButtonLook name={named(labels) || name} />
      </div>
    );
  }
  if (missing || !shown) {
    return (
      <section className="card stack">
        <div className="row apart">
          <Title>{name}</Title>
          <ColumnsButton />
        </div>
        <p className="muted">{missing ? t.arrange.notSet : t.arrange.noRecord}</p>
      </section>
    );
  }
  return (
    // Nothing inside is for now, except to try again.
    <div inert={!read.error && !arranged}>
      <WidgetCard
        widget={{
          key: "preview",
          labels: named(labels) ? labels : { [own]: name },
          component: component.key,
          form: component.form?.id ?? null,
          object,
          guard: definition.guard ?? null,
          opens: Boolean(definition.opens),
          // As the server does: only from a screen without a record, or by a direct link.
          adds:
            definition.adds && (from || (path.length === 1 && path[0]!.startsWith(`${object}.`)))
              ? { labels: definition.adds.labels, field: null, met: true, otherwise: null }
              : null,
          size,
          tabs: {},
        }}
        data={read}
        open={nowhere}
      />
    </div>
  );
}

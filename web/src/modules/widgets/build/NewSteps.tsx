/** A new widget: its form, its object, then what it shows, which are its settings. */
import { useState } from "react";
import { Link, useLocation, useNavigate } from "react-router";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, LinkButton } from "../../../ui/controls.tsx";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { pathToModule } from "../../schemas/objects/place.ts";
import { formInReach, goesOn, homeOf, objectsOn, rootsOf } from "../arrange/editor.ts";
import { blockOf, isOfProgram } from "../blocks.ts";
import { needsOne, reshaped, type Settings } from "../definition.ts";
import type { WidgetTrip } from "../roundTrip.ts";
import { reached } from "../tree/paths.ts";
import { titleOf } from "./title.ts";
import { WidgetExample } from "./WidgetExample.tsx";
import { type Kept, type Loaded, placeInHistory, Return, type Started, WidgetEditor } from "./WidgetEditor.tsx";

/** Each one is in the state of the address: the browser goes back from one to the other. */
type Step =
  | { type: "form"; component: string | null }
  | { type: "object"; component: string; module: string | null; object: string | null }
  | { type: "settings"; settings: Settings };

interface Props extends Omit<Loaded, "lock"> {
  /** Key of the block whose objects are offered. `null`: all of them. */
  module: string | null;
  /** The page that asked for it. */
  trip: WidgetTrip | null;
  screen: ArrangedScreen | null;
  resumed: Kept | null;
  returned: unknown;
}

export function NewSteps({ module, trip, screen, resumed, returned, ...loaded }: Props) {
  const { data, side } = loaded;
  const { tenant, path, can } = useTenant();
  const { pathname, search, state, key: address } = useLocation();
  const navigate = useNavigate();
  /** Back from the page of a guard, which knows nothing of the steps. */
  const [back] = useState(() =>
    resumed ? { address, step: { type: "settings", settings: resumed.first } as const } : null,
  );
  /** What is chosen in each, by its address, while the next one is not there. */
  const [chosen, setChosen] = useState<Record<string, Step>>({});
  const step: Step =
    chosen[address] ??
    (state as { step?: Step } | null)?.step ??
    (back?.address === address ? back.step : { type: "form", component: null });
  const choose = (next: Step) => setChosen((before) => ({ ...before, [address]: next }));
  /** Where the first one is in the history of the browser. */
  const start = (state as Started | null)?.start ?? placeInHistory();
  const go = (next: Step) => void navigate(pathname + search, { state: { step: next, start } });
  const origin = useOrigin();
  const [asked, setAsked] = useState(false);
  const languages = [...languagesOf(tenant), "en" as const];
  /** Those that a page can show, and whether it only shows several of them. */
  const ways = screen && reached(objectsOn({ ...data, screen }), rootsOf({ ...data, screen }));
  const onlyMany = (object: string) =>
    ways !== null && !ways.some((way) => way.object === object && !way.many);
  const makes = can("schemas.create_modules");
  const offered = (component: WidgetComponent) =>
    data.objects
      // Those of a module take the right to make them.
      .filter(({ object }) => makes || isOfProgram(data, object))
      .filter(({ object }) => formInReach({ ...data, screen }, component, object))
      .filter(({ object }) => !module || blockOf(data.structure, object) === module)
      .filter(({ object }) => !ways || ways.some((way) => way.object === object))
      .filter(({ object }) => !(needsOne(component) && onlyMany(object)))
      .toSorted((a, b) => named(a.one).localeCompare(named(b.one), culture));

  if (step.type === "settings") {
    const { settings } = step;
    const component = data.components.find(({ key }) => key === settings.component)!;
    return (
      <WidgetEditor
        {...loaded}
        lock={null}
        widget={null}
        first={settings}
        several={onlyMany}
        starts={ways ?? []}
        choices={offered(component)}
        trip={trip}
        resumed={resumed}
        returned={returned}
      />
    );
  }

  const component =
    step.component === null
      ? undefined
      : data.components.find(({ key }) => key === step.component);
  /** The modules where it can go, those of the CRM first. Not asked when it is already known. */
  const homes = (component: WidgetComponent) => {
    if (module) return [];
    const blocks = new Set(offered(component).map(({ object }) => blockOf(data.structure, object)));
    return [
      ...data.structure.blocks.map(({ key, names }) => ({ key, name: ownName(names) })),
      ...data.modules
        .map(({ key, labels }) => ({ key, name: named(labels) }))
        .toSorted((a, b) => a.name.localeCompare(b.name, culture)),
    ].filter(({ key }) => blocks.has(key));
  };
  const objectsIn = (component: WidgetComponent, home: string | null) =>
    offered(component).filter(({ object }) => blockOf(data.structure, object) === home);
  /** Chosen from the start when there is no other. */
  const onlyObject = (component: WidgetComponent, home: string | null) => {
    const [first, ...others] = objectsIn(component, home);
    return first && others.length === 0 ? first.object : null;
  };
  /** Of the page that asks: it only shows what this module needs. */
  const home = homeOf({ ...data, screen });
  const cancel = <LinkButton to={path(trip?.back ?? origin ?? "objets")}>{t.common.cancel}</LinkButton>;
  const next = () => {
    setAsked(true);
    if (!component) return;
    if (step.type === "form") {
      setAsked(false);
      const all = homes(component);
      // The one of the page that asks is chosen already: it can be changed.
      const usual = module ?? all.find(({ key }) => key === home)?.key ?? null;
      const only = all.length === 1 ? all[0]!.key : usual;
      return go({
        type: "object",
        component: component.key,
        module: only,
        object: onlyObject(component, only),
      });
    }
    const object = data.objects.find((one) => one.object === step.object);
    if (!object) return;
    setAsked(false);
    const definition = {
      ...reshaped({}, component, object.information, onlyMany(object.object)),
      ...(component.opens && { opens: true }),
    };
    go({
      type: "settings",
      settings: {
        labels: titleOf(object, !needsOne(component), languages, component.reading === "button"),
        component: component.key,
        object: object.object,
        definition,
      },
    });
  };
  return (
    <Layout
      side={side}
      path={pathname}
      grid={() =>
        step.type === "form" ? (
          <Grid
            subject="form"
            kind={t.building.itsWidgets}
            title={t.building.create}
            groups={[{ key: "form", label: t.arrange.form }]}
            properties={[
              {
                key: "form",
                label: t.arrange.form,
                group: "form",
                type: "custom",
                render: ({ "aria-labelledby": label }) => (
                  <Cards
                    label={label}
                    two
                    value={step.component}
                    cards={data.components
                      // Those that no object here can have are only of other modules.
                      .filter((one) => (!one.form && goesOn(screen, one.key)) || offered(one).length > 0)
                      .map(({ key, names, form }) => ({
                        key,
                        name: named(names),
                        under: data.modules.find((one) => one.key === form?.module)?.labels,
                      }))}
                    onChoose={(key) => choose({ type: "form", component: key })}
                  />
                ),
              },
            ]}
            values={{}}
            errors={asked && !component ? { form: t.building.chooseForm } : {}}
            onSubmit={next}
            footer={
              <>
                <Button type="submit" primary data-continues>
                  {t.arrange.next}
                </Button>
                {cancel}
              </>
            }
          />
        ) : (
          <Grid
            subject="object"
            kind={named(component!.names)}
            title={t.building.create}
            groups={[
              ...(module
                ? []
                : [{ key: "module", label: t.objects.module, help: t.building.whichHelp }]),
              {
                key: "object",
                label: t.objects.object,
                help: screen ? t.building.reachable(named(screen.names)) : t.building.objectHelp,
              },
            ]}
            properties={[
              ...(module
                ? []
                : [
                    {
                      key: "module",
                      label: t.objects.module,
                      group: "module",
                      type: "custom",
                      render: ({ "aria-labelledby": label }) => (
                        <Cards
                          name="building-module"
                          label={label}
                          value={step.module}
                          cards={homes(component!)}
                          onChoose={(to) =>
                            choose({ ...step, module: to, object: onlyObject(component!, to) })
                          }
                        />
                      ),
                    } satisfies Property,
                  ]),
              {
                key: "object",
                label: t.objects.object,
                group: "object",
                type: "custom",
                render: ({ "aria-labelledby": label }) => (
                  <>
                    {step.module && (
                      <Cards
                        label={label}
                        value={step.object}
                        cards={objectsIn(component!, step.module).map(({ object, one }) => ({
                          key: object,
                          name: named(one),
                        }))}
                        onChoose={(object) => choose({ ...step, object })}
                      />
                    )}
                    {home && (
                      <p className="wide muted">
                        {t.links.missing}{" "}
                        <Link to={path(pathToModule(home))}>{t.links.chooseModules}</Link>
                      </p>
                    )}
                  </>
                ),
              },
            ]}
            values={{}}
            errors={
              !asked || step.object
                ? {}
                : step.module
                  ? { object: t.arrange.chooseObject }
                  : { module: t.building.chooseModule }
            }
            onSubmit={next}
            footer={
              <>
                <Button type="submit" primary data-continues>
                  {t.arrange.next}
                </Button>
                <Button
                  onClick={() => {
                    setAsked(false);
                    void navigate(-1);
                  }}
                >
                  {t.building.previous}
                </Button>
                {cancel}
              </>
            }
          />
        )
      }
    >
      <div className="building stack">
        {trip && <Return trip={trip}>{t.building.comeBack(trip.into ?? trip.from)}</Return>}
        {component ? (
          <WidgetExample component={component} />
        ) : (
          <div className="card centered">
            <h2>{t.building.create}</h2>
            <p className="muted">{t.building.intro}</p>
          </div>
        )}
      </div>
    </Layout>
  );
}

function Cards({
  name: group = "building-choice",
  label,
  value,
  cards,
  two,
  onChoose,
}: {
  /** Of what is chosen, apart from the others. */
  name?: string;
  /** Id of its name. */
  label: string;
  value: string | null;
  /** `under`: name of the module that it comes from, for those of the company. */
  cards: { key: string; name: string; under?: Labels | undefined }[];
  /** Side by side. */
  two?: boolean;
  onChoose: (key: string) => void;
}) {
  return (
    <div
      className={`wide arrange-cards${two ? " two" : ""}`}
      role="radiogroup"
      aria-labelledby={label}
    >
      {cards.map(({ key, name, under }) => (
        <label key={key}>
          <input
            type="radio"
            name={group}
            checked={value === key}
            onChange={() => onChoose(key)}
          />
          <span>
            <strong>{name}</strong>
            {under && <small>{named(under)}</small>}
          </span>
        </label>
      ))}
    </div>
  );
}

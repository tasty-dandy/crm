/** Building a widget in « Modules »: what it is and shows, wherever it is placed. */
import type { ReactNode } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import { SettingsLockText } from "../../../core/SettingsLock.tsx";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { LoadFailure, Loading, usePageTitle } from "../../../ui/controls.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { objectsOf } from "../../schemas/objects/model.ts";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { useData } from "../../schemas/objects/ObjectsPage.tsx";
import { moduleOf } from "../arrange/editor.ts";
import { useBuilding, usePlacements } from "../arrange/queries.ts";
import { isOfProgram } from "../blocks.ts";
import { MODULE, type WidgetTrip, widgetTripOf } from "../roundTrip.ts";
import { kept, RESUMED } from "../../../core/stash.ts";
import { type Kept, type Loaded, stashOf, WidgetEditor } from "./WidgetEditor.tsx";
import { NewSteps } from "./NewSteps.tsx";
import "../settings.css";
import "../arrange/arrange.css";
import "./build.css";

/**
 * Why the widgets can only be read, by this person or for now. `ofModule`: it is in a module that
 * the company made, which takes the right to make them.
 */
function useWidgetLock(ofModule: boolean): ReactNode {
  const { tenant, can } = useTenant();
  if (ofModule && !can("schemas.create_modules")) {
    return (
      <>
        <strong>{t.common.readOnly}</strong> {t.common.askAccess(t.modules.toEdit, tenant.name)}
      </>
    );
  }
  if (!can("schemas.write")) {
    return (
      <>
        <strong>{t.common.readOnly}</strong> {t.common.askAccess(t.building.toEdit, tenant.name)}
      </>
    );
  }
  return tenant.settings_locked && <SettingsLockText />;
}

/** Loads what « Modules » needs to show a widget instead of an object. */
function Frame({
  about,
  trip,
  children,
}: {
  /** The object that tells which module is shown. */
  about: (data: Loaded["data"]) => string | undefined;
  /** Where someone comes from: they stay in its module. */
  trip: WidgetTrip | null;
  children: (loaded: Omit<Loaded, "lock">) => ReactNode;
}) {
  const { data: objects, waiting } = useData();
  const { data, fresh, error, refetch } = useBuilding();
  if (!objects) return waiting;
  // Someone may have changed a widget since it was last read.
  if (!data || !fresh) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  const { structure, modules } = objects;
  const known = objectsOf(structure);
  const object = known.find((one) => one.object === about(data)) ?? known[0]!;
  const screen = data.screens.find(({ key }) => key === trip?.screen);
  const from = screen && moduleOf({ ...data, screen });
  const side = <ModuleSide structure={structure} modules={modules} module={from ?? object.block} />;
  return children({ data, side, refetch });
}

export function NewWidget() {
  const [params] = useSearchParams();
  const { tenant, path } = useTenant();
  const { state } = useLocation();
  const locked = Boolean(useWidgetLock(false));
  usePageTitle(t.building.create);
  if (locked) return <Navigate to={path("objets")} replace />;
  const resumed = params.has(RESUMED) ? kept<Kept>(tenant.id, stashOf(null)) : null;
  const module = params.get(MODULE);
  const trip = widgetTripOf(params);
  return (
    <Frame
      trip={trip}
      about={({ structure }) =>
        objectsOf(structure).find(({ block }) => block === module)?.object
      }
    >
      {(loaded) => {
        const screen = loaded.data.screens.find(({ key }) => key === trip?.screen);
        return (
          <NewSteps
            {...loaded}
            module={module}
            trip={screen ? trip : null}
            screen={screen ?? null}
            resumed={resumed}
            returned={state}
          />
        );
      }}
    </Frame>
  );
}

export function EditWidget() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const [params] = useSearchParams();
  return (
    <Frame
      trip={widgetTripOf(params)}
      about={({ widgets }) => widgets.find((one) => one.id === id)?.object}
    >
      {(loaded) => {
        const widget = loaded.data.widgets.find((one) => one.id === id);
        // Someone may have deleted it.
        if (!widget) return <Navigate to={path("objets")} replace />;
        return <Known key={id} {...loaded} widget={widget} />;
      }}
    </Frame>
  );
}

function Known({
  widget,
  ...loaded
}: Omit<Loaded, "lock"> & { widget: Loaded["data"]["widgets"][number] }) {
  const { tenant } = useTenant();
  const [params] = useSearchParams();
  const { state, pathname } = useLocation();
  const { data, side } = loaded;
  const lock = useWidgetLock(!isOfProgram(data, widget.object));
  const placements = usePlacements(data, widget);
  if (!placements) return <Loading />;
  const component = data.components.find(({ key }) => key === widget.component);
  if (!component || !data.objects.some(({ object }) => object === widget.object)) {
    // Its records are of a type that this person does not see, or its module is gone.
    return (
      <Layout side={side} path={pathname}>
        <div className="building">
          <p className="card">{t.arrange.hiddenObject}</p>
        </div>
      </Layout>
    );
  }
  return (
    <WidgetEditor
      {...loaded}
      lock={lock}
      widget={widget}
      first={widget}
      several={placements.some(({ way }) => way.many)}
      starts={placements.filter(({ screen }) => screen.object !== null).map(({ way }) => way)}
      choices={data.objects}
      trip={widgetTripOf(params)}
      resumed={params.has(RESUMED) ? kept<Kept>(tenant.id, stashOf(widget.id)) : null}
      returned={state}
    />
  );
}


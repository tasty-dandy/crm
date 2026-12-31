import { type ReactNode, useLayoutEffect } from "react";
import { Link, useLocation, useParams } from "react-router";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { ownName } from "../../../i18n/names.ts";
import type { ExtendedSchema } from "../schema.ts";
import { ItsWidgets } from "../../widgets/build/ItsWidgets.tsx";
import { ItsServices } from "../../services/ItsServices.tsx";
import { ItsEvents } from "../../events/ItsEvents.tsx";
import { ItsWorkflows } from "../../workflows/ItsWorkflows.tsx";
import { ItsForms } from "../../widgets/forms/ItsForms.tsx";
import { ItsPages } from "../../widgets/pages/ItsPages.tsx";
import { LinkButton } from "../../../ui/controls.tsx";
import { ItsObjects, Layout, Side } from "./Layout.tsx";
import { objectsOf } from "./model.ts";
import type { Arrival } from "./scope.ts";
import { ModuleGrid, NeedsGrid, NewModuleGrid } from "./ModuleGrid.tsx";
import { NewObjectGrid } from "./ObjectGrid.tsx";
import { NEW_OBJECT, pathTo, pathToNewObject } from "./place.ts";

interface Props {
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
}

/** A module that the tenant made, or an object to make in it. */
export function ModulePage(props: Props & { schemas: ExtendedSchema[]; lists: ValueList[] }) {
  const [key, what, ...more] = useParams()["*"]!.split("/");
  const typing = (useLocation().state as Arrival | null)?.typing;
  const module = props.modules.find((one) => one.key === key);
  if (!module || more.length > 0 || (what && what !== NEW_OBJECT)) return <UnknownPage />;
  return (
    <InModule {...props} module={module.key} making={what === NEW_OBJECT}>
      {what ? (
        <NewObjectGrid module={module} />
      ) : typing ? (
        <NeedsGrid {...props} module={module} typing={typing} />
      ) : (
        <ModuleGrid {...props} module={module} />
      )}
    </InModule>
  );
}

export function NewModulePage(props: Props) {
  if (useParams()["*"]) return <UnknownPage />;
  return (
    <InModule {...props} module={null}>
      <NewModuleGrid {...props} />
    </InModule>
  );
}

function Shown({ onShown, children }: { onShown: () => void; children: ReactNode }) {
  useLayoutEffect(onShown, [onShown]);
  return children;
}

function InModule({
  structure,
  modules,
  module,
  making = false,
  children,
}: Props & {
  module: string | null;
  /** An object is being made. */
  making?: boolean;
  children: ReactNode;
}) {
  const { pathname } = useLocation();
  const { can, path } = useTenant();
  const objects = objectsOf(structure).filter(({ block }) => block === module);
  return (
    <Layout
      side={
        <Side structure={structure} modules={modules} module={module}>
          <ItsObjects
            structure={structure}
            modules={modules}
            module={module}
            current={making ? NEW_OBJECT : null}
          />
          {module !== null && (
            <>
              <ItsWidgets structure={structure} module={module} />
              <ItsForms module={module} />
              <ItsServices module={module} />
              <ItsWorkflows module={module} />
              <ItsEvents module={module} />
              <ItsPages structure={structure} module={module} />
            </>
          )}
        </Side>
      }
      path={pathname}
      grid={(onShown) => <Shown onShown={onShown}>{children}</Shown>}
    >
      <div className="objects-diagram objects-empty">
        {objects.length > 0 ? (
          <ul className="objects-made">
            {objects.map(({ key, object, names }) => (
              <li key={key}>
                <Link to={path(pathTo(object))}>{ownName(names)}</Link>
              </li>
            ))}
          </ul>
        ) : (
          <>
            <p>
              <strong>{t.modules.empty}</strong>
            </p>
            <p className="muted">{t.modules.emptyHelp}</p>
          </>
        )}
        {module && !making && can("schemas.create_modules") && (
          <LinkButton to={path(pathToNewObject(module))}>{t.modules.addObject}</LinkButton>
        )}
      </div>
    </Layout>
  );
}

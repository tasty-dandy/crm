import { type ReactNode, useLayoutEffect } from "react";
import { useLocation, useParams } from "react-router";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { ItsWidgets } from "../../widgets/build/ItsWidgets.tsx";
import { Layout, Side } from "./Layout.tsx";
import { ModuleGrid, NewModuleGrid } from "./ModuleGrid.tsx";

interface Props {
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
}

/** A module that the tenant made. It has nothing in it yet. */
export function ModulePage(props: Props) {
  const { "*": key } = useParams();
  const module = props.modules.find((one) => one.key === key);
  if (!module) return <UnknownPage />;
  return (
    <Empty {...props} module={module.key}>
      <ModuleGrid {...props} module={module} />
    </Empty>
  );
}

export function NewModulePage(props: Props) {
  if (useParams()["*"]) return <UnknownPage />;
  return (
    <Empty {...props} module={null}>
      <NewModuleGrid {...props} />
    </Empty>
  );
}

function Shown({ onShown, children }: { onShown: () => void; children: ReactNode }) {
  useLayoutEffect(onShown, [onShown]);
  return children;
}

function Empty({
  structure,
  modules,
  module,
  children,
}: Props & { module: string | null; children: ReactNode }) {
  const { pathname } = useLocation();
  return (
    <Layout
      side={
        <Side structure={structure} modules={modules} module={module}>
          <nav aria-label={t.objects.itsObjects}>
            <h2>{t.objects.itsObjects}</h2>
            <p className="muted">{t.modules.noObjectYet}</p>
          </nav>
          {module !== null && <ItsWidgets structure={structure} module={module} />}
        </Side>
      }
      path={pathname}
      grid={(onShown) => <Shown onShown={onShown}>{children}</Shown>}
    >
      <div className="objects-diagram objects-empty">
        <p>
          <strong>{t.modules.empty}</strong>
        </p>
        <p className="muted">{t.modules.emptyHelp}</p>
      </div>
    </Layout>
  );
}

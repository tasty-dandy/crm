/** A service written in Rust: what its file tells, where it comes from, and its versions. */
import { useState } from "react";
import { Navigate, useLocation, useParams } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { RustAction } from "../../../api/types/RustAction.ts";
import type { RustServiceView } from "../../../api/types/RustServiceView.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { Uses } from "../../../core/Uses.tsx";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, LoadFailure, Loading, usePageTitle } from "../../../ui/controls.tsx";
import { Deletion, Grid } from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { pathToModule } from "../../schemas/objects/place.ts";
import { type Arrival, useDeleting } from "../../schemas/objects/scope.ts";
import { type Building, useBuilding } from "../../widgets/arrange/queries.ts";
import { useServiceChange } from "../queries.ts";
import { Content } from "./Content.tsx";
import { rustAddress, useNewest, useRustService } from "./queries.ts";
import { RustTrialCard } from "./RustTrialCard.tsx";
import { VersionDialog } from "./VersionDialog.tsx";
import "../../widgets/settings.css";
import "../../widgets/build/build.css";
import "../services.css";

export function RustPage() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const building = useBuilding();
  const service = useRustService(id);
  if (service.error instanceof ApiError && service.error.status === 404) {
    // Someone may have deleted it.
    return <Navigate to={path("objets")} replace />;
  }
  if (!building.data || !service.data) {
    const failed = building.error ?? service.error;
    const again = () => void Promise.all([building.refetch(), service.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  return <Shown key={id} data={building.data} service={service.data} />;
}

function Shown({ data, service }: { data: Building; service: RustServiceView }) {
  const texts = t.rust;
  const { can, path } = useTenant();
  const { state, pathname } = useLocation();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const module = data.modules.find(({ key }) => key === service.module);
  const name = named(service.labels);
  const { definition: content } = service;
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const [asksDelete, setAsksDelete] = useDeleting();
  /** The version that is looked at. */
  const [looked, setLooked] = useState<string | null>(null);
  // Only whoever can build has a registry asked.
  const builds = !readOnly && can("schemas.create_modules");
  const newest = useNewest(service.id, builds);
  const others = (newest.data?.versions ?? []).filter((one) => one !== content.version);
  const newer = newest.data?.newer ?? null;
  const actionOf = (key: RustAction) => service.actions.find((one) => one.key === key)!;
  const [gone, setGone] = useState(false);
  const deleting = actionOf("delete");
  const remove = useServiceChange<void>(
    ({ perform }) => perform(deleting, "DELETE", rustAddress(service.id)),
    { onDone: () => setGone(true) },
  );
  usePageTitle(name);
  if (gone) return <Navigate to={path(pathToModule(service.module))} replace />;
  if (!module) return <UnknownPage />;

  const from = { ...READ_ONLY, group: "from" };
  const properties: Property[] = [
    { ...READ_ONLY, key: "name", label: t.common.name, help: texts.nameHelp },
    { ...READ_ONLY, key: "key", label: t.objects.key },
    { ...from, key: "registry", label: texts.registry, ...(!service.registry_name && { help: texts.registryGone }) },
    { ...from, key: "package", label: texts.package },
    {
      key: "version",
      label: texts.version,
      group: "from",
      type: "custom",
      render: ({ id }) => (
        <div id={id} className="stack tight">
          <span>{content.version}</span>
          {newer && <span>{texts.isOut(newer)}</span>}
          {builds && newest.error && <span className="muted">{texts.registrySilent(messageOf(newest.error))}</span>}
          {builds && others.length > 0 && (
            <div>
              <Button onClick={() => setLooked(newer ?? others[0]!)}>{newer ? texts.seeChanges : texts.another}</Button>
            </div>
          )}
        </div>
      ),
    },
    { ...READ_ONLY, group: "limits", key: "time", label: texts.maxTime },
    {
      key: "used_by",
      label: t.services.usedBy,
      group: "uses",
      type: "custom",
      render: ({ id }) =>
        service.used_by.length > 0 ? (
          <div id={id}>
            <Uses uses={service.used_by} />
          </div>
        ) : (
          <span id={id} className="muted">
            {t.services.unused}
          </span>
        ),
    },
  ];
  return (
    <>
      <Layout
        side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
        path={pathname}
        grid={() => (
          <Grid
            subject={`${service.id}${readOnly ? " locked" : ""}`}
            kind={texts.kind(named(module.labels))}
            title={name}
            lock={lock?.why}
            done={done}
            groups={[
              { key: "general", label: t.objects.general },
              { key: "from", label: texts.from },
              { key: "limits", label: texts.limits },
              { key: "uses", label: t.services.uses },
            ]}
            properties={properties}
            values={{
              name,
              key: service.key,
              registry: service.registry_name ? `${service.registry_name} (${content.registry})` : content.registry,
              package: content.package,
              time: texts.seconds(service.max_seconds),
            }}
            errors={{}}
            onChange={() => {}}
            footer={
              lock ? (
                lock.action
              ) : (
                <Button danger onClick={() => setAsksDelete(true)}>
                  {t.common.delete}
                </Button>
              )
            }
          />
        )}
      >
        <div className="building stack">
          <Content content={content} />
          <RustTrialCard key={content.digest} service={service} action={actionOf("try")} />
        </div>
      </Layout>
      {looked !== null && (
        <VersionDialog
          service={service}
          action={actionOf("change_version")}
          versions={others}
          version={looked}
          onLook={setLooked}
          onClose={() => setLooked(null)}
          onDone={(version) => {
            setLooked(null);
            setDone(texts.changed(version));
          }}
        />
      )}
      {asksDelete && (
        <Deletion
          name={name}
          what={ownName(deleting.names)}
          off={deleting.off}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setAsksDelete(false);
            remove.reset();
          }}
        >
          {t.services.unused}
        </Deletion>
      )}
    </>
  );
}

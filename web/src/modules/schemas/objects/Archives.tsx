/** A module, an object or a table that is archived: looked at, brought back, or erased. */
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useLayoutEffect, useMemo, useState } from "react";
import { useNavigate, useParams } from "react-router";
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import type { ModuleRestoration } from "../../../api/types/ModuleRestoration.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { Diagram, type DiagramLink, type DiagramTable } from "../../../diagram/index.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { enumeration, number } from "../../../i18n/words.ts";
import type { Group, Property } from "../../../property-grid/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
} from "../../../ui/controls.tsx";
import { wholeDayOf } from "../../../ui/format.ts";
import { heldText } from "../held.ts";
import { ownObjectName } from "../keys.ts";
import { useArchives } from "../queries.ts";
import { addressOf, archiveAt, pathToArchive } from "./archives.ts";
import { Grid } from "./Grid.tsx";
import { ItsObjects, Layout, Side } from "./Layout.tsx";
import { READ_ONLY } from "./ListGrid.tsx";
import { useModuleLock } from "./ModuleGrid.tsx";
import { pathTo, pathToModule } from "./place.ts";
import { RemoveButton, useWholeChange } from "./Removal.tsx";
import type { Arrival } from "./scope.ts";

interface Props {
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
}

export function ArchivePage({ structure, modules }: Props) {
  const { can } = useTenant();
  const rest = useParams()["*"] ?? "";
  const archives = useArchives();
  if (!can("schemas.write")) return <UnknownPage />;
  if (!archives.data) {
    return archives.error ? (
      <LoadFailure error={archives.error} retry={() => void archives.refetch()} />
    ) : (
      <Loading />
    );
  }
  const archive = archiveAt(archives.data, rest);
  if (!archive) return <UnknownPage />;
  const whole = archive.kind === "module";
  return (
    <Layout
      side={
        <Side
          structure={structure}
          modules={modules}
          module={whole ? null : archive.module}
          archived={whole ? archive : undefined}
        >
          {!whole && (
            <ItsObjects
              structure={structure}
              modules={modules}
              module={archive.module}
              current={pathToArchive(archive)}
            />
          )}
        </Side>
      }
      path={rest}
      grid={(onShown) => (
        <ArchiveGrid
          key={rest}
          archive={archive}
          archives={archives.data}
          modules={modules}
          structure={structure}
          onShown={onShown}
        />
      )}
    >
      <Inside archive={archive} />
    </Layout>
  );
}

/** Its tables, as they were. */
function Inside({ archive }: { archive: ModuleArchive }) {
  const { tables, labels } = archive;
  const drawn = useMemo(() => {
    const own = new Set(tables.map(({ table }) => table));
    const all = tables.map(
      ({ table, labels: names, to, fields }): DiagramTable => ({
        key: table,
        title: named(names),
        // All of them are grey.
        tone: "main",
        dotted: true,
        label: [named(names), to ? t.objects.part : t.objects.object, t.links.archivedNote].join(
          ", ",
        ),
        column: to && own.has(to) ? "right" : "left",
        fields: fields.map((field, index) => ({
          key: String(index),
          label: named(field),
          detail: "",
        })),
      }),
    );
    const links = tables.flatMap(({ table, to, labels: names }): DiagramLink[] =>
      to && own.has(to)
        ? [
            {
              key: table,
              label: `${named(names)} → ${named(tables.find((one) => one.table === to)!.labels)}`,
              from: { table },
              to,
              ends: [t.objects.manyShort, t.objects.one],
            },
          ]
        : [],
    );
    return { tables: all, links };
  }, [tables]);
  return (
    <div className="objects-middle">
      <p className="objects-look muted">{t.removal.lookOnly}</p>
      <div className="objects-diagram">
        {drawn.tables.length > 0 && (
          <Diagram
            {...drawn}
            selected={null}
            onSelect={nothing}
            texts={{
              title: t.objects.diagramOf(named(labels)),
              tableHelp: t.objects.tableHelp,
              linkHelp: t.objects.linkHelp,
              link: t.objects.link,
              zoomIn: t.objects.zoomIn,
              zoomOut: t.objects.zoomOut,
              zoom: t.objects.zoom,
              fit: t.objects.fit,
              focus: t.objects.focus,
              tidy: t.objects.tidy,
            }}
            locale={culture}
          />
        )}
      </div>
    </div>
  );
}

/** There is nothing to change there. */
const nothing = () => {};

function ArchiveGrid({
  archive,
  archives,
  modules,
  structure,
  onShown,
}: Props & {
  archive: ModuleArchive;
  archives: ModuleArchive[];
  onShown: () => void;
}) {
  const texts = t.removal;
  const { production, path } = useTenant();
  const navigate = useNavigate();
  const lock = useModuleLock(texts.elsewhere, texts.openFirst);
  const [restoring, setRestoring] = useState(false);
  useLayoutEffect(onShown, [onShown]);
  const { kind, module, key, labels, archived_at, by, held, needs } = archive;
  const name = named(labels);
  // Alone, it only comes back in a module that is there.
  const home = modules.find((one) => one.key === module);
  const why = kind !== "module" && !home ? texts.withModule : lock?.why;
  const properties: Property[] = [
    { ...READ_ONLY, key: "on", label: texts.on, group: "archiving" },
    { ...READ_ONLY, key: "by", label: texts.by, group: "archiving" },
    ...held.map(({ table, labels: names }) => ({
      ...READ_ONLY,
      key: table,
      label: named(names),
      group: "kept",
    })),
    { ...READ_ONLY, key: "key", label: t.objects.key },
    ...(kind === "module" ? [] : [{ ...READ_ONLY, key: "module", label: t.objects.module }]),
  ];
  const needed = needs.map((one) => {
    const aside = archives.find((other) => other.kind === "module" && other.key === one);
    const live = modules.find((other) => other.key === one);
    const block = structure.blocks.find((other) => other.key === one);
    return {
      key: one,
      label: aside
        ? t.links.archived(named(aside.labels))
        : live
          ? named(live.labels)
          : block
            ? ownName(block.names)
            : one,
      to: aside ? pathToArchive(aside) : live ? pathToModule(one) : null,
    };
  });
  const groups: Group[] = [
    { key: "archiving", label: texts.archiving },
    { key: "kept", label: texts.kept },
    { key: "general", label: t.objects.general },
    ...(kind === "module"
      ? [
          {
            key: "needs",
            label: t.modules.needs,
            rows: {
              items: needed.map(({ key: one, label }) => ({ key: one, label })),
              empty: t.modules.none,
              onOpen: (opened: string) => {
                const to = needed.find((one) => one.key === opened)?.to;
                if (to) void navigate(path(to));
              },
            },
          },
        ]
      : []),
  ];
  return (
    <>
      <Grid
        subject={`archived ${pathToArchive(archive)}${lock ? " locked" : ""}`}
        kind={{ module: t.objects.module, object: t.objects.object, table: t.objects.part }[kind]}
        title={name}
        about={production ? texts.notice : texts.noticeHere}
        lock={why}
        groups={groups}
        properties={properties}
        values={{
          on: wholeDayOf(archived_at),
          by: by ?? "",
          ...Object.fromEntries(held.map(({ table, count }) => [table, number(count)])),
          key,
          module: home ? named(home.labels) : module,
        }}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              {(kind === "module" || home) && (
                <Button primary onClick={() => setRestoring(true)}>
                  {texts.restore}
                </Button>
              )}
              <RemoveButton
                what={archive}
                name={name}
                label={texts.erase}
                to={home ? pathToModule(module) : "objets"}
              />
            </>
          )
        }
      />
      {restoring && <Restoration archive={archive} onClose={() => setRestoring(false)} />}
    </>
  );
}

/** Where it is once it is back. */
const backTo = ({ kind, module, key }: ModuleArchive) =>
  kind === "object" ? pathTo(ownObjectName({ module, key })) : pathToModule(module);

function Restoration({ archive, onClose }: { archive: ModuleArchive; onClose: () => void }) {
  const texts = t.removal;
  const { tenant, api, path } = useTenant();
  const navigate = useNavigate();
  const address = addressOf(archive);
  const { data, error } = useQuery({
    queryKey: [tenant.id, "restoration", address],
    queryFn: () => api<ModuleRestoration>("GET", `${address}/restoration`),
    gcTime: 0,
    retry: false,
  });
  const arrival: Arrival = { notice: texts.restored[archive.kind] };
  const restore = useWholeChange(
    () => api("POST", `${address}/restore`),
    () => void navigate(path(backTo(archive)), { replace: true, state: arrival }),
  );
  const name = named(archive.labels);
  const others = data?.with ?? [];
  const quoted = (names: string[]) => enumeration(names.map(texts.quoted));
  let content: ReactNode = <Loading />;
  if (error) content = <ErrorNote error={error} />;
  else if (data) {
    const names = archive.tables.map(({ labels }) => named(labels));
    content = (
      <>
        {others.length > 0 && (
          <div className="banner warm">
            <span>{texts.needsToo(name, quoted(others.map(named)))}</span>
          </div>
        )}
        <p>
          {texts.comeBack(quoted(names.length > 0 ? names : [name]))}
          {data.held.length > 0 && ` ${texts.inProduction(heldText(data.held))}`}
        </p>
      </>
    );
  }
  return (
    <Dialog title={texts.restoring(name)} onClose={onClose}>
      {content}
      <ErrorNote error={restore.error} />
      <div className="row">
        <Button primary idle={!data} busy={restore.isPending} onClick={() => restore.mutate()}>
          {others.length > 0 ? texts.restoreAll(others.length + 1) : texts.restore}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

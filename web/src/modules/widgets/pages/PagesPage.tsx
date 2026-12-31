/** Making a page in a module, then composing it. */
import { type ReactNode, useRef, useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import type { OwnPageInput } from "../../../api/types/OwnPageInput.ts";
import type { OwnPageKind } from "../../../api/types/OwnPageKind.ts";
import type { OwnPageUpdate } from "../../../api/types/OwnPageUpdate.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import {
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { objectKeyFor, ownObjectName } from "../../schemas/keys.ts";
import { useArrivals } from "../../schemas/objects/FieldGrid.tsx";
import {
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  newNameProperties,
  newTranslations,
  OtherError,
  renamed,
} from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { keyOf, namesToSend } from "../../schemas/objects/naming.ts";
import { pathToModule } from "../../schemas/objects/place.ts";
import { useStructure } from "../../schemas/objects/queries.ts";
import type { Arrival } from "../../schemas/objects/scope.ts";
import { useOwnModules, useOwnObjects } from "../../schemas/queries.ts";
import { pageAt, pathToPage } from "../address.ts";
import { Arranging } from "../arrange/ArrangePage.tsx";
import { isPageChanged, pageDraftOf } from "../arrange/pageDraft.ts";
import { PageGrid, useShown } from "../arrange/PageGrid.tsx";
import { same } from "../definition.ts";
import { useArrangement, useOwnPages, useWidgetChange } from "../arrange/queries.ts";
import { Shown } from "./Shown.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import "../settings.css";
import "../arrange/arrange.css";

export function ComposePage() {
  const { module = "", page: key = "" } = useParams();
  const { data, error, refetch, isFetchedAfterMount } = useOwnPages();
  const page = data?.find((one) => one.module === module && one.key === key);
  // Someone may have changed it since it was last read.
  if (!data || !isFetchedAfterMount) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  if (!page) return <UnknownPage />;
  return page.kind === "widgets" ? (
    <Composing key={page.id} page={page} reread={refetch} />
  ) : (
    <Bare key={`${page.id} ${page.version}`} page={page} />
  );
}

function Composing({ page, reread }: { page: OwnPage; reread: () => Promise<unknown> }) {
  usePageTitle(named(page.labels));
  const lock = useModuleLock(t.pages.elsewhere);
  const reading = useArrangement(page.screen);
  const arrival = useLocation().state as Arrival | null;
  // Someone else's version replaces what was there.
  const [round, setRound] = useState<{ count: number; done: string | null }>({
    count: 0,
    done: arrival?.notice ?? null,
  });
  if (reading.unknown) return <UnknownPage />;
  if (!reading.data || !reading.fresh) {
    if (!reading.error) return <Loading />;
    return <LoadFailure error={reading.error} retry={() => void reading.refetch()} />;
  }
  const { data } = reading;
  const module = named(data.modules.find(({ key }) => key === page.module)?.labels ?? {});
  const side = <ModuleSide structure={data.structure} modules={data.modules} module={page.module} />;
  if (lock) return <ReadPage page={page} module={module} side={side} lock={lock} />;
  return (
    <Arranging
      key={round.count}
      data={data}
      record={null}
      justDone={round.done}
      own={{ page, module, side }}
      again={async (done) => {
        await Promise.all([reread(), reading.refetch()]);
        setRound(({ count }) => ({ count: count + 1, done: done ?? null }));
      }}
    />
  );
}

/** A list or a title: it has settings, and nothing to compose. */
function Bare({ page }: { page: OwnPage }) {
  usePageTitle(named(page.labels));
  const { path, can } = useTenant();
  const lock = useModuleLock(t.pages.elsewhere);
  const structure = useStructure();
  const modules = useOwnModules();
  const arrival = useLocation().state as Arrival | null;
  const [draft, setDraft] = useState(() => pageDraftOf(page));
  const [failure, setFailure] = useState<Record<string, string>>({});
  const save = useWidgetChange<OwnPageUpdate>(
    (api, input) => api("PUT", `/widgets/pages/${page.module}/${page.key}`, input),
    // What is read again takes the place of the draft.
    { onSaved: () => leaving.kept() },
  );
  const leaving = useUnsavedChanges(isPageChanged(draft, page), send);
  const shows = useShown(page);
  function send() {
    setFailure({});
    save.mutate(
      { ...draft, version: page.version, layout: null },
      {
        onError: (error) => {
          if (!(error instanceof ApiError)) return;
          setFailure({ [error.field ?? ""]: messageOf(error) });
        },
      },
    );
  }
  if (!structure.data || !modules.data) {
    const failed = [structure, modules].find(({ error }) => error);
    if (!failed) return <Loading />;
    return <LoadFailure error={failed.error} retry={() => void failed.refetch()} />;
  }
  const name = named(draft.labels) || named(page.labels);
  const isTitle = page.kind === "title";
  return (
    <Layout
      side={<ModuleSide structure={structure.data} modules={modules.data} module={page.module} />}
      path={page.screen}
      grid={() => (
        <PageGrid
          page={page}
          draft={draft}
          module={named(modules.data.find(({ key }) => key === page.module)?.labels ?? {})}
          onChange={(next) => {
            setDraft(next);
            setFailure({});
          }}
          errors={failure}
          lock={lock}
          {...(!lock && { leaving })}
        />
      )}
    >
      <div className="arrange">
        {!lock && (
          <div className="arrange-bar">
            <p>
              <strong>{isTitle ? name : t.pages.titled(name)}</strong>
            </p>
            <div className="row">
              <LinkButton to={path(pathToModule(page.module))}>{t.common.cancel}</LinkButton>
              <Button primary writes busy={save.isPending} onClick={send}>
                {t.common.save}
              </Button>
            </div>
          </div>
        )}
        <div className="arrange-screen stack">
          <output className="arrange-done">
            {arrival?.notice && <span className="banner good">{arrival.notice}</span>}
          </output>
          <div className="card stack">
            <h2>{shows}</h2>
            <p>{isTitle ? t.pages.titleHelp : t.pages.listHelp}</p>
            {!isTitle && can(page.read) && (
              <p>
                <Link to={path(pageAt(page.module, page.key))}>{t.pages.see}</Link>
              </p>
            )}
          </div>
        </div>
      </div>
      {leaving.dialog}
    </Layout>
  );
}

/** As people see it, where it cannot be composed. */
function ReadPage({
  page,
  module,
  side,
  lock,
}: {
  page: OwnPage;
  module: string;
  side: ReactNode;
  lock: NonNullable<ReturnType<typeof useModuleLock>>;
}) {
  const { can } = useTenant();
  return (
    <Layout
      side={side}
      path={page.screen}
      grid={() => <PageGrid page={page} draft={pageDraftOf(page)} module={module} lock={lock} />}
    >
      <div className="arrange">
        <div className="arrange-screen stack">
          <h2>{named(page.labels)}</h2>
          {can(page.read) ? <Shown page={page} /> : <p className="card">{t.pages.notOpened}</p>}
        </div>
      </div>
    </Layout>
  );
}

export function NewPage() {
  usePageTitle(t.pages.add);
  const { module: key } = useParams();
  const { pathname } = useLocation();
  const structure = useStructure();
  const modules = useOwnModules();
  if (!structure.data || !modules.data) {
    const failed = [structure, modules].find(({ error }) => error);
    if (!failed) return <Loading />;
    return <LoadFailure error={failed.error} retry={() => void failed.refetch()} />;
  }
  const module = modules.data.find((one) => one.key === key);
  if (!module) return <UnknownPage />;
  return (
    <Layout
      side={<ModuleSide structure={structure.data} modules={modules.data} module={module.key} />}
      path={pathname}
      grid={() => <NewPageGrid module={module} />}
    >
      <div className="objects-diagram objects-empty">
        <p>
          <strong>{t.pages.add}</strong>
        </p>
        <p className="muted">{t.pages.intro}</p>
      </div>
    </Layout>
  );
}

const CREATED: Record<OwnPageKind, () => string> = {
  widgets: () => t.pages.created,
  list: () => t.pages.createdList,
  title: () => t.pages.createdTitle,
};

function NewPageGrid({ module }: { module: OwnModule }) {
  const { tenant, path } = useTenant();
  const navigate = useNavigate();
  const lock = useModuleLock(t.pages.elsewhere);
  const [labels, setLabels] = useState<Labels>({});
  const [inMenu, setInMenu] = useState(false);
  /** Type of the records of a list, or what else it shows. */
  const [shows, setShows] = useState<string>("widgets");
  const objects = (useOwnObjects().data ?? []).filter((one) => one.module === module.key);
  const listed = objects.find((one) => ownObjectName(one) === shows);
  const kind: OwnPageKind = listed ? "list" : shows === "title" ? "title" : "widgets";
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  // One that is taken is refused: the key shown is always the one it gets.
  const key = keyOf(labels, [], objectKeyFor);
  const [asked, setAsked] = useState(key);
  const add = useWidgetChange<Labels, OwnPage>(
    async (api, names) => {
      const input: OwnPageInput = {
        key,
        labels: namesToSend(tenant, names, LABELS),
        kind,
        object: listed ? shows : null,
        in_menu: inMenu,
      };
      return api("POST", `/widgets/pages/${module.key}`, input);
    },
    {
      onDone: (page) => {
        leaving.release();
        goTo(pathToPage(page.module, page.key), { notice: CREATED[page.kind]() });
      },
    },
  );
  const properties: Property[] = lock
    ? []
    : [
        {
          key: "object",
          label: t.pages.shows,
          group: "general",
          type: "choice",
          required: true,
          choices: [
            { value: "widgets", label: t.pages.kinds.widgets },
            ...objects.map((one) => ({
              value: ownObjectName(one),
              label: t.pages.listOf(named(one.plurals)),
            })),
            { value: "title", label: t.pages.kinds.title },
          ],
        },
        ...newNameProperties(tenant, false),
        { ...READ_ONLY, key: "key", label: t.objects.key, help: t.objects.keyHelp },
        ...(kind === "title"
          ? []
          : [
              {
                key: "in_menu",
                label: t.pages.inMenu,
                group: "menu",
                type: "boolean",
                required: true,
              } satisfies Property,
            ]),
      ];
  const errors = errorsOf(add.error, properties);
  // It was about another key.
  if (asked !== key) delete errors["key"];
  function create() {
    if (add.isPending) return;
    setAsked(key);
    add.mutate(labels);
  }
  return (
    <>
      <Grid
        form={toSave}
        subject={lock ? "new page locked" : "new page"}
        kind={t.pages.inModule(named(module.labels))}
        title={t.pages.add}
        lock={lock?.why}
        groups={
          lock
            ? []
            : [
                {
                  key: "general",
                  label: t.objects.general,
                  help: kind === "title" ? t.pages.titleHelp : t.pages.atFirst,
                },
                ...(kind === "title" ? [] : [{ key: "menu", label: t.pages.menu }]),
                ...newTranslations(tenant),
              ]
        }
        properties={properties}
        values={{ ...nameValues(labels), object: shows, key, in_menu: inMenu }}
        onChange={(property, value) => {
          if (property === "in_menu") setInMenu(value === true);
          else if (property === "object") {
            const next = objects.find((one) => ownObjectName(one) === value);
            setShows(String(value));
            // The name of the records is a good start, unless someone typed another one.
            const proposed = listed ? listed.plurals : {};
            if (same(labels, proposed) || Object.values(labels).every((name) => !name)) {
              setLabels(next ? next.plurals : {});
            }
          }
          else setLabels(renamed(labels, property, value) ?? labels);
          setTouched(true);
        }}
        errors={errors}
        {...(!lock && { onSubmit: create })}
        footer={
          <>
            {lock ? (
              lock.action
            ) : (
              <>
                <OtherError error={add.error} properties={properties} />
                <Button type="submit" primary busy={add.isPending}>
                  {t.pages.create}
                </Button>
              </>
            )}
            <Button onClick={() => void navigate(path(pathToModule(module.key)))}>
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}

/** Making a page in a module, then composing it. */
import { type ReactNode, useRef, useState } from "react";
import { useLocation, useNavigate, useParams } from "react-router";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import type { OwnPageInput } from "../../../api/types/OwnPageInput.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import {
  Button,
  LoadFailure,
  Loading,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { objectKeyFor } from "../../schemas/keys.ts";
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
import { ItsObjects, Layout, Side } from "../../schemas/objects/Layout.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { keyOf, namesToSend } from "../../schemas/objects/naming.ts";
import { pathToModule } from "../../schemas/objects/place.ts";
import { useStructure } from "../../schemas/objects/queries.ts";
import type { Arrival } from "../../schemas/objects/scope.ts";
import { useOwnModules } from "../../schemas/queries.ts";
import { pathToPage } from "../address.ts";
import { Arranging } from "../arrange/ArrangePage.tsx";
import { pageDraftOf } from "../arrange/pageDraft.ts";
import { PageGrid } from "../arrange/PageGrid.tsx";
import { useArrangement, useOwnPages, useWidgetChange } from "../arrange/queries.ts";
import { ItsWidgets } from "../build/ItsWidgets.tsx";
import { ItsPages } from "./ItsPages.tsx";
import { Shown } from "./Shown.tsx";
import "../settings.css";
import "../arrange/arrange.css";

interface Known {
  structure: Structure;
  modules: OwnModule[];
}

/** What is in the module, beside one of its pages. */
const sideOf = ({ structure, modules }: Known, module: string) => (
  <Side structure={structure} modules={modules} module={module}>
    <ItsObjects structure={structure} modules={modules} module={module} current={null} />
    <ItsWidgets structure={structure} module={module} />
    <ItsPages module={module} />
  </Side>
);

export function ComposePage() {
  const { module = "", page: key = "" } = useParams();
  const { data, error, refetch, isFetchedAfterMount } = useOwnPages();
  const page = data?.find((one) => one.module === module && one.key === key);
  // Someone may have changed it since it was last read.
  if (!data || !isFetchedAfterMount) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  return page ? <Composing key={page.id} page={page} reread={refetch} /> : <UnknownPage />;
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
  const side = sideOf(data, page.module);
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
      side={sideOf({ structure: structure.data, modules: modules.data }, module.key)}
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

function NewPageGrid({ module }: { module: OwnModule }) {
  const { tenant, path } = useTenant();
  const navigate = useNavigate();
  const lock = useModuleLock(t.pages.elsewhere);
  const [labels, setLabels] = useState<Labels>({});
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  // One that is taken is refused: the key shown is always the one it gets.
  const key = keyOf(labels, [], objectKeyFor);
  const [asked, setAsked] = useState(key);
  const add = useWidgetChange<Labels, OwnPage>(
    async (api, names) => {
      const input: OwnPageInput = { key, labels: namesToSend(tenant, names, LABELS) };
      return api("POST", `/widgets/pages/${module.key}`, input);
    },
    {
      onDone: (page) => {
        leaving.release();
        goTo(pathToPage(page.module, page.key), { notice: t.pages.created });
      },
    },
  );
  const properties: Property[] = lock
    ? []
    : [
        ...newNameProperties(tenant, false),
        { ...READ_ONLY, key: "key", label: t.objects.key, help: t.objects.keyHelp },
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
                { key: "general", label: t.objects.general, help: t.pages.atFirst },
                ...newTranslations(tenant),
              ]
        }
        properties={properties}
        values={{ ...nameValues(labels), key }}
        onChange={(property, value) => {
          setLabels(renamed(labels, property, value) ?? labels);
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

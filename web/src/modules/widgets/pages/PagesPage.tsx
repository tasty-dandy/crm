/** Making a page in a module, then composing it. */
import { type ReactNode, useRef, useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import type { OwnPageInput } from "../../../api/types/OwnPageInput.ts";
import type { OwnPageKind } from "../../../api/types/OwnPageKind.ts";
import type { OwnPageUpdate } from "../../../api/types/OwnPageUpdate.ts";
import { openedFrom } from "../../../core/addresses.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Group } from "../../../property-grid/index.ts";
import {
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { keepTyped } from "../../../ui/typing.ts";
import { objectKeyFor } from "../../schemas/keys.ts";
import { useArrivals } from "../../schemas/objects/FieldGrid.tsx";
import {
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  OtherError,
  renamed,
} from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { keyOf, namesToSend } from "../../schemas/objects/naming.ts";
import { groupOf, propertyOf } from "../../schemas/objects/parameters.ts";
import { pathToModule } from "../../schemas/objects/place.ts";
import { useStructure } from "../../schemas/objects/queries.ts";
import type { Arrival } from "../../schemas/objects/scope.ts";
import { useOwnModules } from "../../schemas/queries.ts";
import { pathToNewTitle, pathToPage } from "../address.ts";
import { Arranging } from "../arrange/ArrangePage.tsx";
import { actionOf, isPageChanged, type PageDraft, pageDraftOf } from "../arrange/pageDraft.ts";
import { PageGrid } from "../arrange/PageGrid.tsx";
import { useArrangement, useNewPageForm, useOwnPages, useWidgetChange } from "../arrange/queries.ts";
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
    <Title key={page.id} page={page} />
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

/** It has settings, and nothing to compose. */
function Title({ page }: { page: OwnPage }) {
  usePageTitle(named(page.labels));
  const { path } = useTenant();
  const lock = useModuleLock(t.pages.elsewhere);
  const structure = useStructure();
  const modules = useOwnModules();
  const arrival = useLocation().state as Arrival | null;
  const [draft, setDraft] = useState(() => pageDraftOf(page));
  const [known, setKnown] = useState(page.version);
  const [sent, setSent] = useState<PageDraft | null>(null);
  const [failure, setFailure] = useState<Record<string, string>>({});
  const update = actionOf(page, "update");
  const save = useWidgetChange<OwnPageUpdate>(
    (_, input, perform) => {
      setSent(draft);
      return perform(update, "PUT", `/widgets/pages/${page.module}/${page.key}`, input);
    },
    { onSaved: () => leaving.kept() },
  );
  // What is read again takes the place of the draft, but for what was typed since it was sent.
  if (known !== page.version) {
    setKnown(page.version);
    setSent(null);
    setDraft(sent ? keepTyped(sent, pageDraftOf(page), draft) : pageDraftOf(page));
  }
  const leaving = useUnsavedChanges(isPageChanged(draft, page), send);
  function send() {
    setFailure({});
    save.mutate(
      { ...draft, version: page.version, layout: null },
      {
        onError: (error) => {
          setSent(null);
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
              <strong>{name}</strong>
            </p>
            <div className="row">
              <LinkButton to={path(pathToModule(page.module))}>{t.common.cancel}</LinkButton>
              <SaveButton changed={isPageChanged(draft, page)} busy={save.isPending} onClick={send} />
            </div>
          </div>
        )}
        <div className="arrange-screen stack">
          <output className="arrange-done">
            {arrival?.notice && <span className="banner good">{arrival.notice}</span>}
          </output>
          <div className="card stack">
            <h2>{t.pages.kinds.title}</h2>
            <p>{t.pages.titleHelp}</p>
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

export const NewPage = () => <Making kind="widgets" />;
/** It only groups others in the menu: it is no page. */
export const NewTitle = () => <Making kind="title" />;

function Making({ kind }: { kind: OwnPageKind }) {
  const { path } = useTenant();
  const isTitle = kind === "title";
  const name = isTitle ? t.pages.addTitle : t.pages.add;
  usePageTitle(name);
  const { module: key } = useParams();
  const { pathname } = useLocation();
  const origin = useOrigin();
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
      grid={() => <NewPageGrid key={kind} module={module} kind={kind} />}
    >
      <div className="objects-diagram objects-empty">
        <p>
          <strong>{name}</strong>
        </p>
        <p className="muted">{isTitle ? t.pages.titleHelp : t.pages.intro}</p>
        {!isTitle && (
          <p>
            <Link className="link" to={path(openedFrom(pathToNewTitle(module.key), origin))}>
              {t.pages.addTitle}
            </Link>
          </p>
        )}
      </div>
    </Layout>
  );
}

const CREATED: Record<OwnPageKind, () => string> = {
  widgets: () => t.pages.created,
  title: () => t.pages.createdTitle,
};

interface NewProps {
  module: OwnModule;
  kind: OwnPageKind;
}

function NewPageGrid(props: NewProps) {
  const { data, error } = useNewPageForm(props.module.key, props.kind);
  return data ? <New {...props} form={data} /> : <ErrorNote error={error} />;
}

function New({ module, kind, form }: NewProps & { form: ActionForm }) {
  const isTitle = kind === "title";
  const title = isTitle ? t.pages.addTitle : t.pages.add;
  const { tenant, path } = useTenant();
  const navigate = useNavigate();
  const origin = useOrigin();
  const lock = useModuleLock(t.pages.elsewhere);
  const [labels, setLabels] = useState<Labels>({});
  const [inMenu, setInMenu] = useState(false);
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  // One that is taken is refused: the key shown is always the one it gets.
  const key = keyOf(labels, [], objectKeyFor);
  const [asked, setAsked] = useState(key);
  const add = useWidgetChange<Labels, OwnPage>(
    async (_, names, perform) => {
      const input: OwnPageInput = {
        key,
        labels: namesToSend(tenant, names, LABELS),
        kind,
        in_menu: inMenu,
      };
      return perform(form.action, "POST", `/widgets/pages/${module.key}`, input);
    },
    {
      onDone: (page) => {
        leaving.release();
        goTo(pathToPage(page.module, page.key), { notice: CREATED[page.kind]() });
      },
    },
  );
  const properties = lock ? [] : form.parameters.map((one) => propertyOf(one));
  const errors = errorsOf(add.error, properties);
  // It was about another key.
  if (asked !== key) delete errors["key"];
  const about = isTitle ? t.pages.titleHelp : t.pages.atFirst;
  const explained = (group: Group) =>
    group.key === "general" ? { ...group, help: about } : group;
  function create() {
    if (add.isPending) return;
    setAsked(key);
    add.mutate(labels);
  }
  return (
    <>
      <Grid
        form={toSave}
        subject={`new ${isTitle ? "title" : "page"}${lock ? " locked" : ""}`}
        making
        kind={t.pages.inModule(named(module.labels))}
        title={title}
        lock={lock?.why}
        groups={lock ? [] : form.groups.map(groupOf).map(explained)}
        properties={properties}
        values={{ ...nameValues(labels), key, in_menu: inMenu }}
        onChange={(property, value) => {
          if (property === "in_menu") setInMenu(value === true);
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
                  {isTitle ? t.pages.createTitle : t.pages.create}
                </Button>
              </>
            )}
            <Button onClick={() => void navigate(path(origin ?? pathToModule(module.key)))}>
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}

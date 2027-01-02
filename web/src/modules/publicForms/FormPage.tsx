/** Setting a public form in « Modules »: what it asks, what becomes of it, and where it is. */
import { type ReactNode, useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { FormDeed } from "../../api/types/FormDeed.ts";
import type { NewPublicForm as NewInput } from "../../api/types/NewPublicForm.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { PublicFormObject } from "../../api/types/PublicFormObject.ts";
import type { PublicFormUpdate } from "../../api/types/PublicFormUpdate.ts";
import type { PublicFormView } from "../../api/types/PublicFormView.ts";
import type { Structure } from "../../api/types/Structure.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { Uses } from "../../core/Uses.tsx";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LOCK_NOTE,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { useTyped } from "../../ui/typing.ts";
import { Deletion, LABELS } from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { namesToSend } from "../schemas/objects/naming.ts";
import { pathToModule } from "../schemas/objects/place.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { type Arrival, useDeleting } from "../schemas/objects/scope.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { automationOnPath } from "../workflows/automations/address.ts";
import { publicFormPath } from "./address.ts";
import { Deposits } from "./Deposits.tsx";
import { aboutObject, EMPTY, formKeyOf, inputOf, isToldBeside } from "./draft.ts";
import { Editor } from "./Editor.tsx";
import { Opening } from "./Opening.tsx";
import { Preview } from "./Preview.tsx";
import { addressOf, FORMS, useFormChange, useFormObjects, usePublicFormActions, usePublicForms } from "./queries.ts";
import "../widgets/build/build.css";
import "./publicForms.css";

interface Loaded {
  module: OwnModule;
  modules: OwnModule[];
  structure: Structure;
  objects: PublicFormObject[];
}

/** The page of a form of this module, once all that it needs is there. */
function Frame({ module: key, children }: { module: string; children: (loaded: Loaded) => ReactNode }) {
  const { path } = useTenant();
  const { pathname } = useLocation();
  const [modules, structure, objects] = [useOwnModules(), useStructure(), useFormObjects(key)];
  if (!modules.data || !structure.data || !objects.data) {
    const failed = [modules, structure, objects].find(({ error }) => error);
    return failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    );
  }
  const module = modules.data.find((one) => one.key === key);
  if (!module) return <UnknownPage />;
  const known = { structure: structure.data, modules: modules.data };
  return (
    <Layout side={<ModuleSide {...known} module={key} />} path={pathname}>
      <div className="building stack">
        <BackLink to={path(pathToModule(key))}>{named(module.labels)}</BackLink>
        {children({ ...known, module, objects: objects.data })}
      </div>
    </Layout>
  );
}

export function NewPublicForm() {
  const [params] = useSearchParams();
  const module = params.get(MODULE);
  const actions = usePublicFormActions();
  if (!module) return <UnknownPage />;
  if (!actions.data) {
    return actions.error ? (
      <LoadFailure error={actions.error} retry={() => void actions.refetch()} />
    ) : (
      <Loading />
    );
  }
  const adding = actions.data.find(({ key }) => key === "add")!;
  return (
    <Frame key={module} module={module}>
      {(loaded) => <Making {...loaded} adding={adding} />}
    </Frame>
  );
}

function Making({ module, objects, adding }: Loaded & { adding: Action<FormDeed> }) {
  const texts = t.publicForms;
  const { tenant, path, perform } = useTenant();
  const lock = useModuleLock();
  usePageTitle(texts.create);
  const [first] = useState(() => (objects[0] ? aboutObject(EMPTY, objects[0]) : EMPTY));
  const [draft, setDraft] = useState(first);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(draft !== first, toSave);
  const add = useFormChange(
    () => {
      // Refuses one without a name in English, that the key is made from.
      const names = namesToSend(tenant, draft.labels, LABELS);
      const others = draft.languages.map((one) => [one, draft.labels[one] ?? ""]);
      const input: NewInput = {
        module: module.key,
        key: formKeyOf(draft.labels),
        form: { ...draft, labels: { ...names, ...Object.fromEntries(others) } },
      };
      return perform<PublicFormView>(adding, "POST", FORMS, input);
    },
    ({ id }) => {
      leaving.release();
      const state: Arrival = { notice: texts.created };
      leaving.leave(path(publicFormPath(id)), { replace: true, state });
    },
  );
  return (
    <>
      <h1>{texts.create}</h1>
      <p className="muted">{texts.intro}</p>
      <LockBanner lock={lock} />
      {objects.length === 0 ? (
        <p className="card">{texts.noObject}</p>
      ) : (
        <form
          ref={toSave}
          className="stack"
          onSubmit={(event) => {
            event.preventDefault();
            add.mutate(undefined);
          }}
        >
          <Editor
            {...{ draft, objects }}
            setDraft={(changed) => {
              setDraft(changed);
              if (add.error) add.reset();
            }}
            isNew
            readOnly={lock !== null}
            error={add.error}
          />
          {!lock && (
            <div className="card stack">
              <Refusal error={add.error} />
              <div className="row">
                <Button type="submit" primary busy={add.isPending}>
                  {ownName(adding.names)}
                </Button>
                <LinkButton to={path(pathToModule(module.key))}>{t.common.cancel}</LinkButton>
              </div>
            </div>
          )}
        </form>
      )}
      {leaving.dialog}
    </>
  );
}

/** What is told beside a field is far from the button: this leads there. */
function Refusal({ error }: { error: unknown }) {
  if (!isToldBeside(error)) return <ErrorNote error={error} />;
  return (
    <p role="alert" className="banner alert">
      {t.publicForms.seeAbove}
    </p>
  );
}

function LockBanner({ lock }: { lock: ReturnType<typeof useModuleLock> }) {
  if (!lock) return null;
  return (
    <div className="banner warm">
      <span id={LOCK_NOTE}>{lock.why}</span>
      {lock.action}
    </div>
  );
}

export function EditPublicForm() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const forms = usePublicForms();
  if (!forms.data) {
    return forms.error ? (
      <LoadFailure error={forms.error} retry={() => void forms.refetch()} />
    ) : (
      <Loading />
    );
  }
  const form = forms.data.find((one) => one.id === id);
  // Someone may have deleted it.
  if (!form) return <Navigate to={path("objets")} replace />;
  return (
    <Frame key={id} module={form.module}>
      {(loaded) => <Editing {...loaded} form={form} />}
    </Frame>
  );
}

function Editing({ module, objects, form }: Loaded & { form: PublicFormView }) {
  const texts = t.publicForms;
  const { tenant, path, perform } = useTenant();
  const { state } = useLocation();
  const lock = useModuleLock();
  const { typed, draft, setTyped, sends, keeps } = useTyped(inputOf(form));
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const [asked, setAsked] = useState<"preview" | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  usePageTitle(named(form.labels));
  const of = (key: FormDeed) => form.actions.find((one) => one.key === key)!;
  const [changing, deleting] = [of("change"), of("delete")];
  const url = addressOf(form.id);
  // The one that was read before typing: another one saved since is not written over.
  const [version, setVersion] = useState(form.version);
  const save = useFormChange(
    () => {
      sends(draft);
      const input: PublicFormUpdate = { version: typed ? version : form.version, form: draft };
      return perform<PublicFormView>(changing, "PUT", url, input);
    },
    (saved) => {
      setVersion(saved.version);
      setDone(keeps() ? texts.saved : null);
    },
  );
  const remove = useFormChange(async () => {
    await perform(deleting, "DELETE", url);
    // Before the forms are read again: this one is not there any more.
    leaving.release();
    leaving.leave(path(pathToModule(module.key)), { replace: true });
  });
  return (
    <>
      <div className="row apart">
        <h1>{named(form.labels)}</h1>
        <Button onClick={() => setAsked("preview")}>{texts.preview}</Button>
      </div>
      <output className={done ? "banner" : undefined}>{done}</output>
      <LockBanner lock={lock} />
      <Opening form={form} />
      <form
        ref={toSave}
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (typed) save.mutate(undefined);
        }}
      >
        <Editor
          {...{ draft, objects }}
          setDraft={(changed) => {
            if (!typed) setVersion(form.version);
            setTyped(changed);
            setDone(null);
            if (save.error) save.reset();
          }}
          isNew={false}
          readOnly={lock !== null}
          error={save.error}
        />
        {!lock && (
          <div className="card stack">
            <Refusal error={save.error} />
            <div className="row">
              <SaveButton changed={typed !== null} busy={save.isPending} />
              <Button danger onClick={() => setAsksDelete(true)}>
                {t.common.delete}
              </Button>
            </div>
          </div>
        )}
      </form>
      <section className="card stack" aria-label={texts.next}>
        <h2>{texts.next}</h2>
        <p>{texts.sends(texts.eventName(named(form.labels)))}</p>
        {form.heard_by.length > 0 ? (
          <>
            <p className="muted">{texts.heardBy}</p>
            <Uses uses={form.heard_by} />
          </>
        ) : (
          <p className="muted">{texts.nobodyListens}</p>
        )}
        {!lock && (
          <div className="row">
            <LinkButton to={path(automationOnPath(module.key, `event.${form.event}`, form.object))}>
              {t.automations.create}
            </LinkButton>
          </div>
        )}
      </section>
      {tenant.is_admin && <Deposits id={form.id} />}
      {asked === "preview" && (
        <Preview id={form.id} unsaved={typed !== null} onClose={() => setAsked(null)} />
      )}
      {asksDelete && (
        <Deletion
          name={named(form.labels)}
          what={ownName(deleting.names)}
          off={deleting.off}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate(undefined)}
          onClose={() => {
            setAsksDelete(false);
            remove.reset();
          }}
        >
          {texts.deleteHelp}
        </Deletion>
      )}
      {leaving.dialog}
    </>
  );
}

/** « Contrats externes » in « Modules »: adding what another program can be asked, and reading it. */
import { type FormEvent, useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { ExternalContractInput } from "../../../api/types/ExternalContractInput.ts";
import type { ExternalContractReading } from "../../../api/types/ExternalContractReading.ts";
import type { ExternalContractReread } from "../../../api/types/ExternalContractReread.ts";
import type { ExternalContractUpdate } from "../../../api/types/ExternalContractUpdate.ts";
import type { ExternalContracts } from "../../../api/types/ExternalContracts.ts";
import type { ExternalContractView } from "../../../api/types/ExternalContractView.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { Uses } from "../../../core/Uses.tsx";
import { t } from "../../../i18n/index.ts";
import { messageOf, problemOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LOCK_NOTE,
  SaveButton,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { moment } from "../../../ui/format.ts";
import { useTyping } from "../../../ui/typing.ts";
import { Deletion, Grid } from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { pathToModule } from "../../schemas/objects/place.ts";
import { type Arrival, useDeleting } from "../../schemas/objects/scope.ts";
import { ContractFile } from "../../webhooks/ContractFile.tsx";
import { sorted } from "../../widgets/arrange/editor.ts";
import { Others } from "../../widgets/arrange/grids.tsx";
import { type Building, useBuilding } from "../../widgets/arrange/queries.ts";
import { MODULE } from "../../widgets/roundTrip.ts";
import { contractPath, FOR_SERVICE, newServicePath } from "../address.ts";
import { fullName } from "../queries.ts";
import { addedBy, Approved, ToApprove } from "./Approval.tsx";
import { accessOf } from "./methods.ts";
import { Methods } from "./Methods.tsx";
import {
  CONTRACTS,
  contractAddress,
  MAX_SIZE,
  useContractChange,
  useExternalContract,
  useExternalContracts,
} from "./queries.ts";
import { Reading } from "./Reading.tsx";
import { NewCategory } from "../categories/CategoryDialogs.tsx";
import { categoryChoices, NONE, useCategories } from "../categories/queries.ts";
import "../../widgets/build/build.css";
import "./contracts.css";

export function NewContract() {
  const [params] = useSearchParams();
  const { data, error, refetch } = useBuilding();
  const contracts = useExternalContracts();
  if (!data || !contracts.data) {
    const failed = error ?? contracts.error;
    const again = () => void Promise.all([refetch(), contracts.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  return <Adding key={module.key} data={data} module={module} action={contracts.data.add} />;
}

function Adding({
  data,
  module,
  action,
}: {
  data: Building;
  module: OwnModule;
  action: ExternalContracts["add"];
}) {
  const texts = t.contracts;
  const { path } = useTenant();
  const { pathname } = useLocation();
  const origin = useOrigin();
  const lock = useModuleLock();
  const [read, setRead] = useState<ExternalContractReading | null>(null);
  const [name, setName] = useState("");
  const [site, setSite] = useState("");
  const [category, setCategory] = useState(NONE);
  const categories = useCategories().data;
  const [categorizing, setCategorizing] = useState(false);
  const [asked, setAsked] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(read !== null, toSave);
  usePageTitle(texts.create);
  /** A service waits for it. */
  const forService = useSearchParams()[0].has(FOR_SERVICE);
  const back = path(origin ?? (forService ? newServicePath(module.key) : pathToModule(module.key)));
  const add = useContractChange<ExternalContractInput, ExternalContractView>(
    ({ perform }, input) => perform(action, "POST", CONTRACTS, input),
    {
      onSaved: unsaved.release,
      onDone: (added) => {
        const arrival: Arrival = { notice: texts.added };
        const next = forService ? newServicePath(module.key, fullName(added)) : contractPath(added.id);
        unsaved.leave(path(next), { replace: true, state: arrival });
      },
    },
  );
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setAsked(true);
    if (!read || !name.trim() || add.isPending) return;
    add.mutate({ module: module.key, name, category: category || null, url: read.url, site, files: read.files });
  };
  const nameProblem = asked && !name.trim() ? t.reasons.required : problemOf(add.error, "name");
  const siteProblem = problemOf(add.error, "site");
  const categoryProblem = problemOf(add.error, "category");
  return (
    <>
      <Layout
        side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
        path={pathname}
      >
        <div className="building stack">
          {lock ? (
            <>
              <p id={LOCK_NOTE} className="banner warm">
                <span>{lock.why}</span>
              </p>
              <div className="row">{lock.action}</div>
            </>
          ) : (
            <>
              <Reading
                onRead={(now) => {
                  setRead(now);
                  setAsked(false);
                  add.reset();
                  if (!now) return;
                  setName(now.title ?? "");
                  setSite(now.sites[0]!);
                }}
              />
              {read ? (
                <form ref={toSave} className="card stack" onSubmit={submit}>
                  <div>
                    <h2>{texts.wasRead}</h2>
                    <output>{texts.summary(read.title, read.version, read.methods)}</output>
                  </div>
                  <TextInput
                    label={texts.name}
                    required
                    autoComplete="off"
                    help={texts.nameHelp}
                    value={name}
                    onChange={setName}
                    error={nameProblem}
                  />
                  <div className="stack tight">
                    <Select
                      label={t.categories.choose}
                      value={category}
                      onChange={setCategory}
                      options={[{ value: NONE, label: t.categories.without }, ...categoryChoices(categories)]}
                      error={categoryProblem}
                    />
                    {categories && !categories.add.off && (
                      <p className="muted">
                        {t.categories.missing}{" "}
                        <Button onClick={() => setCategorizing(true)}>
                          {ownName(categories.add.names)}
                        </Button>
                      </p>
                    )}
                  </div>
                  <Select
                    label={texts.site}
                    help={read.sites.length > 1 ? texts.sitesHelp : texts.siteHelp}
                    value={site}
                    onChange={setSite}
                    options={read.sites.map((one) => ({ value: one, label: one }))}
                    error={siteProblem}
                  />
                  {add.error && !nameProblem && !siteProblem && !categoryProblem && <ErrorNote error={add.error} />}
                  <div className="row">
                    <Button type="submit" primary busy={add.isPending}>
                      {ownName(action.names)}
                    </Button>
                    <LinkButton to={back}>{t.common.cancel}</LinkButton>
                  </div>
                </form>
              ) : (
                <div className="row">
                  <LinkButton to={back}>{t.common.cancel}</LinkButton>
                </div>
              )}
            </>
          )}
        </div>
      </Layout>
      {categorizing && categories && (
        <NewCategory
          action={categories.add}
          onClose={() => setCategorizing(false)}
          onDone={({ key }) => {
            setCategory(key);
            setCategorizing(false);
          }}
        />
      )}
      {unsaved.dialog}
    </>
  );
}

export function SeeContract() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const { data, error, refetch } = useBuilding();
  const contract = useExternalContract(id);
  const [round, setRound] = useState(0);
  const failed = error ?? contract.error;
  if (contract.error instanceof ApiError && contract.error.status === 404) {
    // Someone may have deleted it.
    return <Navigate to={path("objets")} replace />;
  }
  if (!data || !contract.data) {
    const again = () => void Promise.all([refetch(), contract.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === contract.data.module);
  if (!module) return <UnknownPage />;
  return (
    <Seeing
      key={`${id} ${round}`}
      data={data}
      module={module}
      contract={contract.data}
      again={async () => {
        await contract.refetch();
        setRound(round + 1);
      }}
    />
  );
}

type Question = "conflict" | "category" | ExternalContractReread;

/** What can be typed about one. */
const settingsOf = ({ name, category, site }: ExternalContractView) => ({
  name,
  category: category ?? NONE,
  site,
});

function Seeing({
  data,
  module,
  contract,
  again,
}: {
  data: Building;
  module: OwnModule;
  contract: ExternalContractView;
  again: () => Promise<void>;
}) {
  const texts = t.contracts;
  const { path } = useTenant();
  const { state, pathname } = useLocation();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const [first, setFirst] = useState(() => settingsOf(contract));
  const [settings, setSettings] = useState(first);
  const [version, setVersion] = useState(contract.version);
  const [question, setQuestion] = useState<Question | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const [refused, setRefused] = useState<string | null>(null);
  const categories = useCategories().data;
  const changed =
    settings.name !== first.name ||
    settings.category !== first.category ||
    settings.site !== first.site;
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, toSave);
  usePageTitle(contract.name);

  const { sends, keeps } = useTyping(settings, setSettings, setFirst);
  const save = useContractChange<ExternalContractReread | null, ExternalContractView>(
    ({ perform }, read) => {
      sends(settings);
      const { name, category } = settings;
      // The other program may not name its former site any more.
      const site = !read || read.sites.includes(settings.site) ? settings.site : read.sites[0]!;
      const input: ExternalContractUpdate = {
        name,
        category: category || null,
        site,
        files: read?.files ?? null,
        version,
      };
      return perform(contract.change, "PUT", contractAddress(contract.id), input);
    },
    {
      onDone: (saved) => {
        const whole = keeps(settingsOf(saved));
        setVersion(saved.version);
        const told = question === null ? t.services.saved : texts.moved(saved.contract_version);
        setDone(whole ? told : null);
        setQuestion(null);
      },
    },
  );
  const send = (read: ExternalContractReread | null) =>
    save.mutate(read, {
      onError: (error) => {
        const reason = error instanceof ApiError ? error.reason?.reason : null;
        if (reason === "external_contract_changed") setQuestion("conflict");
      },
    });
  const reread = useContractChange<string | null, ExternalContractReread>(
    ({ api }, text) => api("POST", `${contractAddress(contract.id)}/read`, { text }),
    {
      onDone: (read) => {
        if (read.same) setDone(texts.same);
        else setQuestion(read);
      },
    },
  );
  const read = (text: string | null) => {
    setDone(null);
    setRefused(null);
    reread.mutate(text);
  };
  const remove = useContractChange<void>(({ perform }) => perform(contract.delete, "DELETE", contractAddress(contract.id)), {
    onSaved: unsaved.release,
    onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
  });

  const { approval } = contract;
  const properties: Property[] = [
    { key: "name", label: texts.name, group: "general", type: "text", required: true, readOnly },
    {
      key: "category",
      label: t.categories.one,
      group: "general",
      type: "choice",
      readOnly,
      choices: categoryChoices(categories),
      ...(!readOnly &&
        categories &&
        !categories.add.off && {
          action: {
            label: ownName(categories.add.names),
            onClick: () => setQuestion("category"),
          },
        }),
    },
    { ...READ_ONLY, key: "contract_version", label: texts.version },
    { ...READ_ONLY, key: "origin", label: texts.comes, group: "origin" },
    { ...READ_ONLY, key: "read_at", label: texts.readAt, group: "origin" },
    ...(approval
      ? [
          {
            ...READ_ONLY,
            key: "added_by",
            label: approval.by && !approval.by.made ? texts.approval.changedBy : texts.approval.added,
            group: "origin",
          },
        ]
      : []),
    {
      key: "site",
      label: texts.site,
      group: "called",
      type: "choice",
      required: true,
      readOnly,
      choices: contract.sites.map((value) => ({ value, label: value })),
      help: texts.siteHelp,
    },
    ...(approval
      ? [
          {
            key: "approval",
            label: texts.approval.title,
            group: "called",
            type: "custom" as const,
            render: () => <Approved contract={contract} approval={approval} />,
          },
        ]
      : []),
    {
      key: "access",
      label: texts.access,
      group: "called",
      type: "custom",
      help: contract.access.length > 0 ? texts.accessHelp : undefined,
      render: ({ id }) => (
        <span id={id} className="lines">
          {contract.access.length > 0
            ? contract.access.map((one) => <span key={JSON.stringify(one)}>{accessOf(one)}</span>)
            : texts.noAccess}
        </span>
      ),
    },
  ];
  const values = {
    name: settings.name,
    category: settings.category || null,
    contract_version: contract.contract_version ?? texts.noVersion,
    origin: contract.url ?? texts.fromFile,
    read_at: moment(contract.read_at),
    site: settings.site,
    ...(approval && { added_by: addedBy(approval) }),
  };
  const problems: Record<string, string> = {
    ...(save.error && { [(save.error instanceof ApiError && save.error.field) || ""]: messageOf(save.error) }),
    ...((refused || reread.error) && {
      "": `${refused ?? messageOf(reread.error)} ${texts.nothingChanged}`,
    }),
  };
  const { placed: errors, others } = sorted(question === null ? problems : {}, properties);
  return (
    <>
      <Layout
        side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
        path={pathname}
        grid={() => (
          <Grid
            form={toSave}
            subject={`${contract.id}${readOnly ? " locked" : ""}`}
            kind={texts.kind(named(module.labels))}
            title={contract.name}
            lock={lock?.why}
            done={done}
            groups={[
              { key: "general", label: t.objects.general },
              { key: "origin", label: texts.origin },
              { key: "called", label: texts.called },
            ]}
            properties={properties}
            values={values}
            errors={errors}
            onChange={(property, value) => {
              setSettings((now) => ({ ...now, [property]: String(value ?? "") }));
              setDone(null);
              if (save.error) save.reset();
            }}
            {...(!readOnly && { onSubmit: () => !save.isPending && send(null) })}
            footer={
              lock ? (
                lock.action
              ) : (
                <>
                  <Others texts={others} />
                  <SaveButton changed={changed} busy={save.isPending} />
                  {contract.url === null ? (
                    <ContractFile
                      label={texts.again}
                      max={MAX_SIZE}
                      busy={reread.isPending}
                      onRead={({ text }) => read(text)}
                      onRefused={(why) => {
                        reread.reset();
                        setDone(null);
                        setRefused(why);
                      }}
                    />
                  ) : (
                    <Button writes busy={reread.isPending} onClick={() => read(null)}>
                      {reread.isPending ? t.webhooks.reading : texts.again}
                    </Button>
                  )}
                  <Button danger onClick={() => setAsksDelete(true)}>
                    {t.common.delete}
                  </Button>
                </>
              )
            }
          />
        )}
      >
        <div className="building stack">
          {approval && <ToApprove contract={contract} approval={approval} />}
          <Methods contract={contract} />
        </div>
      </Layout>
      {question !== null && typeof question === "object" && (
        <Moved
          contract={contract}
          read={question}
          site={settings.site}
          error={save.error}
          busy={save.isPending}
          onKeep={() => {
            setQuestion(null);
            save.reset();
          }}
          onMove={() => send(question)}
        />
      )}
      {question === "conflict" && (
        <Dialog title={messageOf(save.error)} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again()}>
              {t.arrange.seeTheirs}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.arrange.stay}</Button>
          </div>
        </Dialog>
      )}
      {question === "category" && categories && (
        <NewCategory
          action={categories.add}
          onClose={() => setQuestion(null)}
          onDone={({ key }) => {
            setSettings((now) => ({ ...now, category: key }));
            setQuestion(null);
          }}
        />
      )}
      {asksDelete && (
        <Deletion
          name={contract.name}
          what={ownName(contract.delete.names)}
          off={contract.delete.off}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setAsksDelete(false);
            remove.reset();
          }}
        >
          {texts.deleteHelp}
        </Deletion>
      )}
      {unsaved.dialog}
    </>
  );
}

/** « Le contrat a changé »: what is different, and who it touches. Nothing moved yet. */
function Moved({
  contract,
  read,
  site,
  error,
  busy,
  onKeep,
  onMove,
}: {
  contract: ExternalContractView;
  read: ExternalContractReread;
  site: string;
  error: unknown;
  busy: boolean;
  onKeep: () => void;
  onMove: () => void;
}) {
  const texts = t.contracts;
  const { contract_version: before } = contract;
  const now = read.contract_version;
  // Two readings can have the same version.
  const told = before !== null && now !== null && before !== now;
  const users = new Map(contract.methods.map(({ key, used_by }) => [key, used_by]));
  return (
    <Dialog title={texts.hasChanged} onClose={onKeep}>
      <p>{told ? texts.versions(before, now) : texts.sameVersion}</p>
      {read.changes.length === 0 && <p>{texts.noMethodChanged}</p>}
      {(["changed", "gone", "new"] as const).map((what) => {
        const those = read.changes.filter((change) => change.what === what);
        if (those.length === 0) return null;
        return (
          <section key={what} className="stack tight">
            <h3>{texts.changes[what](those.length)}</h3>
            <ul className="contract-changes">
              {those.map(({ method }) => {
                const used = users.get(method) ?? [];
                return (
                  <li key={method}>
                    <code>{method}</code>
                    {used.length > 0 && (
                      <>
                        <span className="muted"> {texts.touches}</span>
                        <Uses uses={used} />
                      </>
                    )}
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
      {!read.sites.includes(site) && <p>{texts.siteGone(site, read.sites[0]!)}</p>}
      <ErrorNote error={error} />
      <div className="row">
        <Button primary busy={busy} onClick={onMove}>
          {told ? texts.move(now) : texts.moveOn}
        </Button>
        <Button onClick={onKeep}>{told ? texts.keep(before) : texts.keepOld}</Button>
      </div>
    </Dialog>
  );
}

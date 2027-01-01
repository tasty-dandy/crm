/** What a module does with a message that another program sends: its steps, in order. */
import { useRef, useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../api/error.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { Structure } from "../../api/types/Structure.ts";
import type { TransactionShown } from "../../api/types/TransactionShown.ts";
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import type { TransactionTrial } from "../../api/types/TransactionTrial.ts";
import type { TransactionTrialInput } from "../../api/types/TransactionTrialInput.ts";
import type { WebhookExposed } from "../../api/types/WebhookExposed.ts";
import { useAction } from "../../api/useAction.ts";
import { useOrigin } from "../../core/origin.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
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
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Deletion } from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { pathToModule } from "../schemas/objects/place.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import type { Arrival } from "../schemas/objects/scope.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { useLinkedTables, useOwnModules, useOwnObjects, useSchemas } from "../schemas/queries.ts";
import { PAGE as SERVICES_PAGE, useExposedMethods, versionPage } from "../webhooks/queries.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { transactionPath } from "./address.ts";
import { exampleOf } from "./example.ts";
import { readableOf } from "./proposals.ts";
import { TRANSACTIONS, useTransactionChange, useTransactions } from "./queries.ts";
import { StepCard } from "./StepCard.tsx";
import { type Draft, draftsOf, nextTarget, parentStep, starter, type Target, targetsOf, toSend } from "./steps.ts";
import { Review } from "./Review.tsx";
import { Trial } from "./Trial.tsx";
import "../widgets/build/build.css";
import "./transactions.css";

interface Known {
  structure: Structure;
  modules: OwnModule[];
  targets: (module: string) => Target[];
  schemas: ExtendedSchema[];
  transactions: TransactionShown[];
  /** Nothing for those who only read: the contracts are not for them. */
  exposed: WebhookExposed[];
}

/** All that a transaction is made with. */
function useKnown() {
  const { can } = useTenant();
  const sets = can("schemas.create_modules");
  const structure = useStructure();
  const modules = useOwnModules();
  const objects = useOwnObjects();
  const linked = useLinkedTables();
  const schemas = useSchemas();
  const transactions = useTransactions();
  const exposed = useExposedMethods(sets);
  const all = [structure, modules, objects, linked, schemas, transactions, ...(sets ? [exposed] : [])];
  const data: Known | undefined =
    structure.data && modules.data && objects.data && linked.data && schemas.data && transactions.data &&
    (!sets || exposed.data)
      ? {
          structure: structure.data,
          modules: modules.data,
          targets: (module) => targetsOf(module, objects.data, linked.data),
          schemas: schemas.data,
          transactions: transactions.data,
          exposed: exposed.data ?? [],
        }
      : undefined;
  return {
    data,
    error: all.find(({ error }) => error)?.error ?? null,
    refetch: () => Promise.all(all.filter(({ error }) => error).map((one) => one.refetch())),
    transactions,
  };
}

export function NewTransaction() {
  const [params] = useSearchParams();
  const { data, error, refetch } = useKnown();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  return <Editing key={module.key} data={data} module={module} transaction={null} />;
}

export function EditTransaction() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const { data, error, refetch, transactions } = useKnown();
  const [round, setRound] = useState(0);
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const transaction = data.transactions.find((one) => one.id === id);
  if (!transaction) {
    // It may have been made just now.
    if (transactions.isFetching) return <Loading />;
    return <Navigate to={path("objets")} replace />;
  }
  const module = data.modules.find(({ key }) => key === transaction.module);
  if (!module) return <UnknownPage />;
  return (
    <Editing
      key={`${id} ${round}`}
      data={data}
      module={module}
      transaction={transaction}
      again={async () => {
        await transactions.refetch();
        setRound(round + 1);
      }}
    />
  );
}

/** A method of a version of a service, as the choice of a new transaction has it. */
const valueOf = (service: string, version: string, method: string) =>
  JSON.stringify([service, version, method]);

function Editing({
  data,
  module,
  transaction,
  again,
}: {
  data: Known;
  module: OwnModule;
  /** `null` for a new one. */
  transaction: TransactionShown | null;
  again?: () => Promise<void>;
}) {
  const texts = t.transactions;
  const { tenant, path, api } = useTenant();
  const { state, pathname } = useLocation();
  const origin = useOrigin();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const targets = data.targets(module.key);
  const [about, setAbout] = useState(
    transaction
      ? valueOf(transaction.service_id, transaction.contract_version, transaction.method)
      : "",
  );
  const [serviceId, version, method] = about
    ? (JSON.parse(about) as [string, string, string])
    : ["", "", ""];
  const versionOf = (id: string, name: string) =>
    data.exposed.find((one) => one.id === id && one.contract_version === name);
  const service = versionOf(serviceId, version);
  const message = service ? readableOf(service.contract, method) : [];
  const documentation = service?.contract.methods.find(({ name }) => name === method)?.documentation;
  const first = transaction ? draftsOf(transaction.steps) : [];
  /** As it was last saved. */
  const [saved, setSaved] = useState(() => ({ steps: toSend(first), version: transaction?.version ?? 0 }));
  const [steps, setSteps] = useState<Draft[]>(first);
  const ids = useRef(first.length);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const [deleting, setDeleting] = useState(false);
  const changed = JSON.stringify(toSend(steps)) !== JSON.stringify(saved.steps);
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed || (!transaction && about !== ""), form);
  const serviceName = service?.name ?? transaction?.service;
  const name = about && serviceName ? `${method} · ${texts.of(serviceName, version)}` : method || texts.create;
  usePageTitle(name);

  const save = useTransactionChange<void, TransactionShown>(
    (api) =>
      transaction
        ? api("PUT", `${TRANSACTIONS}/${module.key}/${transaction.id}`, {
            version: saved.version,
            steps: toSend(steps),
          })
        : api("POST", `${TRANSACTIONS}/${module.key}`, {
            service_id: serviceId,
            contract_version: version,
            method,
            steps: toSend(steps),
          }),
    {
      onSaved: () => {
        if (!transaction) unsaved.release();
      },
      onDone: (made) => {
        if (!transaction) {
          const arrival: Arrival = { notice: texts.created };
          return unsaved.leave(path(transactionPath(made.id)), { replace: true, state: arrival });
        }
        setSaved({ steps: toSend(draftsOf(made.steps)), version: made.version });
        // What is typed stays where it is: only what the server left out changes.
        setSteps((now) => made.steps.map((step, index) => ({ ...step, id: now[index]?.id ?? ids.current++ })));
        setDone(texts.saved);
      },
    },
  );
  const remove = useTransactionChange<void>(
    (api) => api("DELETE", `${TRANSACTIONS}/${module.key}/${transaction!.id}`),
    {
      onSaved: unsaved.release,
      onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
    },
  );

  /** The message that someone tries. `null`: nobody wants to. */
  const [tried, setTried] = useState<string | null>(null);
  const trial = useAction({
    mutationFn: async ({ sent, text }: { sent: TransactionStep[]; text: string }) => {
      const body: TransactionTrialInput = {
        service_id: serviceId,
        contract_version: version,
        method,
        steps: sent,
        message: text,
      };
      return { sent, result: await api<TransactionTrial>("POST", `${TRANSACTIONS}/${module.key}/trial`, body) };
    },
  });
  /** What was tried is no longer what is there. */
  const forget = () => {
    if (trial.data || trial.error || trial.isPending) trial.reset();
  };
  const canTry = !readOnly && service !== undefined && steps.length > 0;

  const change = (next: Draft[]) => {
    setSteps(next);
    setDone(null);
    forget();
    if (save.error) save.reset();
  };
  const list = message.find((one) => one.list)?.name;
  const add = (now: Draft[], its = message) => {
    const target = nextTarget(now, targets);
    if (!target) return now;
    const inMessage = its.find((one) => one.list)?.name ?? list;
    const script = starter(target, inMessage);
    return [...now, { id: ids.current++, table: target.table, action: "upsert" as const, key: [], script }];
  };
  const choose = (value: string) => {
    setAbout(value);
    setTried(null);
    forget();
    if (save.error) save.reset();
    if (!value || steps.length > 0) return;
    const [id, name, chosen] = JSON.parse(value) as [string, string, string];
    const its = versionOf(id, name);
    change(add([], its ? readableOf(its.contract, chosen) : []));
  };

  const offered = data.exposed.flatMap((one) =>
    one.contract.methods
      .filter(
        (each) =>
          !data.transactions.some(
            (other) =>
              other.service_id === one.id &&
              other.contract_version === one.contract_version &&
              other.method === each.name,
          ),
      )
      .map((each) => ({
        value: valueOf(one.id, one.contract_version, each.name),
        label: each.name,
        group: texts.of(one.name, one.contract_version),
      })),
  );

  const error = save.error;
  const field = error instanceof ApiError ? error.field : null;
  const reason = error instanceof ApiError ? error.reason : null;
  const conflict = reason?.reason === "transaction_changed" && again;
  // What is about a step is told there, and what is about the message beside it.
  const inStep = field?.startsWith("steps[") ?? false;
  const nothing = !transaction && (targets.length === 0 || offered.length === 0);

  const tryIt = canTry && tried === null && (
    <Button onClick={() => setTried(exampleOf(service, method))}>{texts.trial.open}</Button>
  );

  return (
    <>
      <Layout
        side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
        path={pathname}
      >
        <div className="building stack">
          <form
            ref={form}
            className="stack"
            noValidate
            onSubmit={(event) => {
              event.preventDefault();
              if (!readOnly && !save.isPending) save.mutate();
            }}
          >
            <div>
              {transaction && <p className="muted">{texts.setting}</p>}
              <h2 className="transaction-note">{name}</h2>
            </div>
            <div aria-live="polite">{done && <p className="banner good">{done}</p>}</div>
            {lock && (
              <div className="banner warm">
                <span id={LOCK_NOTE}>{lock.why}</span>
                {lock.action}
              </div>
            )}
            {transaction && !transaction.exposed && <p className="banner warm">{texts.gone}</p>}
            {transaction && again && (
              <Review transaction={transaction} changed={changed} onChecked={again} />
            )}
            {nothing ? (
              <section className="card centered">
                <h3>{targets.length === 0 ? texts.noTable : texts.noEvent}</h3>
                <p className="muted">{targets.length === 0 ? texts.noTableHelp : texts.noEventHelp}</p>
                {targets.length > 0 && tenant.is_admin && (
                  <LinkButton to={path(SERVICES_PAGE)}>{texts.services}</LinkButton>
                )}
              </section>
            ) : (
              <>
                {!transaction && (
                  <section className="card">
                    <Select
                      label={texts.event}
                      help={texts.eventHelp}
                      value={about}
                      disabled={readOnly}
                      onChange={choose}
                      options={[...(about ? [] : [{ value: "", label: texts.choose }]), ...offered]}
                      error={field === "method" ? messageOf(error) : null}
                    />
                  </section>
                )}
                {documentation && (
                  <div className="banner info">
                    <span className="transaction-note">
                      <strong>{texts.documentation}</strong>
                      {t.common.colon}
                      {texts.quoted(documentation)}
                    </span>
                  </div>
                )}
                {(transaction || about) && (
                  <>
                    <ol className="stack">
                      {steps.map((step, index) => (
                        <li key={step.id}>
                          <StepCard
                            steps={steps}
                            index={index}
                            targets={targets}
                            schemas={data.schemas}
                            message={message}
                            readOnly={readOnly}
                            error={error ?? trial.error}
                            onChange={(next) =>
                              change(steps.map((one) => (one.id === step.id ? { ...one, ...next } : one)))
                            }
                            onRemove={() => change(steps.filter((one) => one.id !== step.id))}
                            onMove={(to) => change(moved(steps, index, to))}
                            restart={(table) =>
                              starter(targets.find((one) => one.table === table)!, list)
                            }
                            parent={parentStep(
                              steps,
                              index,
                              targets.find(({ table }) => table === step.table)?.parent ?? null,
                            )}
                          />
                        </li>
                      ))}
                    </ol>
                    {!readOnly && (
                      <div>
                        <Button onClick={() => change(add(steps))}>
                          <Icon name="plus" /> {texts.addStep}
                        </Button>
                      </div>
                    )}
                    <p className="banner plain">{texts.allOrNothing}</p>
                    {service && !service.identifiers[method] && (
                      <div className="banner info">
                        <span>{texts.noIdentifier}</span>
                        {tenant.is_admin && <Link to={path(versionPage(serviceId, version))}>{texts.setIdentifier}</Link>}
                      </div>
                    )}
                    {inStep ? (
                      <p role="alert" className="error">
                        {t.services.toFix}
                      </p>
                    ) : (
                      !conflict && field !== "method" && <ErrorNote error={error} />
                    )}
                  </>
                )}
              </>
            )}
            {!readOnly && (
              <div className="row">
                {transaction ? (
                  <>
                    <SaveButton changed={changed} busy={save.isPending} />
                    {tryIt}
                    <Button danger onClick={() => setDeleting(true)}>
                      {t.common.delete}
                    </Button>
                  </>
                ) : (
                  <>
                    {about && (
                      <Button type="submit" primary busy={save.isPending}>
                        {texts.submit}
                      </Button>
                    )}
                    {tryIt}
                    <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>
                  </>
                )}
              </div>
            )}
          </form>
          {canTry && tried !== null && (
            <Trial
              key={about}
              message={tried}
              onMessage={(text) => {
                setTried(text);
                forget();
              }}
              onTry={() => trial.mutate({ sent: toSend(steps), text: tried })}
              busy={trial.isPending}
              error={trial.error}
              result={trial.data?.result}
              steps={trial.data?.sent ?? []}
              targets={targets}
              schemas={data.schemas}
            />
          )}
        </div>
      </Layout>
      {conflict && (
        <Dialog title={messageOf(error)} onClose={() => save.reset()}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again()}>
              {t.arrange.seeTheirs}
            </Button>
            <Button onClick={() => save.reset()}>{t.arrange.stay}</Button>
          </div>
        </Dialog>
      )}
      {deleting && (
        <Deletion
          name={method}
          what={texts.delete}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setDeleting(false);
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

function moved(steps: Draft[], from: number, to: number): Draft[] {
  const next = [...steps];
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

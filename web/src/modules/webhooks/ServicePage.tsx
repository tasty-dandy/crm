import { type ReactNode, useRef, useState } from "react";
import { useNavigate, useParams, useSearchParams } from "react-router";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { MessagesTouched } from "../../api/types/MessagesTouched.ts";
import type { Webhooks } from "../../api/types/Webhooks.ts";
import type { WebhookCopyOffer } from "../../api/types/WebhookCopyOffer.ts";
import type { WebhookServiceInput } from "../../api/types/WebhookServiceInput.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import type { WebhookSource } from "../../api/types/WebhookSource.ts";
import { ApiError, isRefused } from "../../api/error.ts";
import { useAction } from "../../api/useAction.ts";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { Copy, Proposal, useCopy, WaitingTransactions } from "./Copies.tsx";
import { type Accepted, accepted } from "./copies.ts";
import { Identifier } from "./Identifier.tsx";
import { changedIn, type Draft as IdentifierDraft, draftsOf, inputsOf, unfinished } from "./identifier.ts";
import { draftOf, receptionOf, sameReception } from "./reception.ts";
import { isToldInReception, Reception } from "./Reception.tsx";
import { Receiver } from "./Receiver.tsx";
import {
  CREATE_MODULES,
  PAGE,
  servicePage,
  useRefreshWebhooks,
  useWaiting,
  useWebhooks,
  useWebhookService,
  VERSION,
  versionPage,
} from "./queries.ts";
import { RetentionConfirm, RetentionFields } from "./Retention.tsx";
import { freshIn, retentionInput, retentionOf, sameRetention } from "./retention.ts";
import { type From, SourceChoice } from "./Source.tsx";
import { Structure } from "./Structure.tsx";
import { carried, type Marks, sameMarks } from "./structure.ts";
import { VersioningFields, Versions } from "./Versions.tsx";
import { sameVersioning, versioningInput, versioningOf } from "./versions.ts";
import "./webhooks.css";

export function NewWebhookService() {
  usePageTitle(t.webhooks.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? (
    <WithContracts>{(all) => <Form all={all} />}</WithContracts>
  ) : null;
}

export function WebhookServicePage() {
  usePageTitle(t.webhooks.title);
  const { id } = useParams();
  const [params] = useSearchParams();
  const { tenant, can } = useTenant();
  const version = params.get(VERSION);
  if (tenant.is_admin) return <Known key={`${id} ${version}`} id={id!} version={version} />;
  return can(CREATE_MODULES) ? <OnlyTransactions id={id!} /> : null;
}

/** For who makes modules and does not see the services: what is left to copy, and nothing else. */
function OnlyTransactions({ id }: { id: string }) {
  const texts = t.webhooks.copies;
  const { data, error, refetch } = useWaiting();
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  const waiting = data.find((one) => one.id === id);
  return (
    <section className="card stack">
      <h2>{waiting?.name ?? t.webhooks.title}</h2>
      {waiting ? (
        <WaitingTransactions waiting={waiting} />
      ) : (
        <p>{texts.nothingWaits}</p>
      )}
      <p className="muted">{texts.onlyTransactions}</p>
    </section>
  );
}

function Known({ id, version }: { id: string; version: string | null }) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const { data, error, refetch } = useWebhookService(id, version);
  const refresh = useRefreshWebhooks();
  /** Its versions changed here: the form starts again with what there is. */
  const [round, setRound] = useState(0);
  if (data) {
    return (
      <WithContracts>
        {(all) => (
          <Form
            key={round}
            service={data}
            all={all}
            onVersion={async (next) => {
              if (next !== version) return navigate(path(versionPage(id, next)), { replace: true });
              await refresh();
              setRound(round + 1);
            }}
          />
        )}
      </WithContracts>
    );
  }
  return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
}

function WithContracts({ children }: { children: (all: Webhooks) => ReactNode }) {
  const { data, error, refetch } = useWebhooks();
  if (data) return children(data);
  return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
}

/** The contract on the screen, and where it comes from. */
interface Read {
  contract: WebhookContract;
  source: WebhookSource;
}

const sourceOf = ({ url, contract_id }: WebhookServiceView): WebhookSource =>
  url === null ? { from: "space", contract_id } : { from: "address", url, files: null };

function Form({
  service: latest,
  all: { contracts, retention: limit },
  onVersion,
}: {
  service?: WebhookServiceView;
  /** The contracts to choose from, and how long the company lets messages be kept. */
  all: Webhooks;
  /** One was added or taken away: the one to look at then. */
  onVersion?: (version: string) => void;
}) {
  const texts = t.webhooks;
  const { api, path, production } = useTenant();
  const refresh = useRefreshWebhooks();
  const locked = useSettingsLock();
  // As it was when the form opened: what comes later must not undo what is typed.
  const [service] = useState(latest);
  const [name, setName] = useState(service?.name ?? "");
  const [from, setFrom] = useState<From>(service?.url === null ? "space" : "address");
  const [url, setUrl] = useState(service?.url ?? "");
  const [read, setRead] = useState<Read | null>(
    service ? { contract: service.contract, source: sourceOf(service) } : null,
  );
  const [exposed, setExposed] = useState(service?.exposed ?? []);
  const [marks, setMarks] = useState<Marks>(service?.personal ?? {});
  const [identifiers, setIdentifiers] = useState(() => draftsOf(service?.identifiers));
  /** The method whose identifier is not finished, once someone wanted to save it. */
  const [missing, setMissing] = useState<string | null>(null);
  /** The methods already received that would get other identifiers, to be confirmed. */
  const [changing, setChanging] = useState<string[] | null>(null);
  const [lost, setLost] = useState<string[]>([]);
  const [shown, setShown] = useState(service?.contract.methods[0]?.name ?? null);
  const [sender, setSender] = useState(service?.sender ?? "");
  const [draft, setDraft] = useState(() => draftOf(service));
  const [versioning, setVersioning] = useState(() => versioningOf(service));
  const [retention, setRetention] = useState(() => retentionOf(service, limit.usual_days));
  /** The messages already received that would change too, to be confirmed. */
  const [touched, setTouched] = useState<MessagesTouched | null>(null);
  const [deleting, setDeleting] = useState(false);
  /** What is typed above is not what is shown below. */
  const [unread, setUnread] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);

  /** What to start with, once someone wants it. */
  const [copying, setCopying] = useState<Accepted | null>(null);
  const recognised = useAction({
    mutationFn: (source: WebhookSource) =>
      api<WebhookCopyOffer[]>("POST", "/webhooks/recognise", { source }),
  });
  const waiting = useWaiting().data?.find((one) => one.id === service?.id);

  const show = (contract: WebhookContract, source: WebhookSource) => {
    if (!service) {
      setCopying(null);
      recognised.mutate(source);
    }
    const kept = carried(contract, exposed, marks);
    setRead({ contract, source });
    setExposed(kept.exposed);
    setMarks(kept.marks);
    setIdentifiers(
      Object.fromEntries(
        Object.entries(identifiers).filter(([method]) =>
          contract.methods.some(({ name }) => name === method),
        ),
      ),
    );
    setLost(kept.lost);
    setUnread(false);
    if (!contract.methods.some((method) => method.name === shown)) {
      setShown(contract.methods[0]!.name);
    }
  };

  /** Whether the contract below is the one that is asked for above. */
  const matches =
    read?.source.from === from && (read.source.from !== "address" || read.source.url === url.trim());
  const changed = service
    ? name !== service.name ||
      !matches ||
      (read.source.from === "address"
        ? read.source.files !== null
        : read.source.contract_id !== service.contract_id) ||
      exposed.length !== service.exposed.length ||
      exposed.some((method) => !service.exposed.includes(method)) ||
      !sameMarks(marks, service.personal) ||
      changedIn(identifiers, service.identifiers).length > 0 ||
      sender !== service.sender ||
      !sameReception(draft, draftOf(service)) ||
      !sameVersioning(versioning, versioningOf(service)) ||
      !sameRetention(retention, retentionOf(service, limit.usual_days))
    : Boolean(name || url || read || sender) || !sameReception(draft, draftOf());
  const unsaved = useUnsavedChanges(changed, toSave);
  const copy = useCopy(unsaved.release, ({ id }) =>
    unsaved.leave(path(servicePage(id)), { replace: true }),
  );
  const offers = matches && recognised.data?.length ? recognised.data : null;
  const copied = offers && copying;
  const refuse = () => {
    setCopying(null);
    recognised.reset();
    copy.reset();
  };
  const back = () => unsaved.leave(path(PAGE), { replace: true });
  const save = useAction({
    mutationFn: (input: WebhookServiceInput) =>
      service
        ? api<WebhookServiceView>("PUT", `/webhooks/services/${service.id}`, input)
        : api<WebhookServiceView>("POST", "/webhooks/services", input),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    // A new one has an address to give, and waits for its secret.
    onError: (error) => {
      setChanging(null);
      const reason = error instanceof ApiError ? error.reason : null;
      setTouched(reason?.reason === "retention_confirm" ? reason.messages : null);
    },
    onDone: ({ id }) => (service ? back() : unsaved.leave(path(servicePage(id)), { replace: true })),
  });
  /** Of those that had an identifier, and of which messages came, or may have in production. */
  const risky = service
    ? changedIn(identifiers, service.identifiers).filter(
        (method) =>
          service.identifiers[method] && (service.received.includes(method) || production !== null),
      )
    : [];
  /** `confirmed`: the new identifiers, then what becomes of the messages already received. */
  const submit = (confirmed: boolean, recalculates = false) => {
    if (locked || save.isPending || copy.isPending) return;
    if (copied) return copy.mutate({ name, source: read!.source, value: copied });
    if (!read || !matches) return setUnread(true);
    const incomplete = unfinished(identifiers);
    setMissing(incomplete);
    if (incomplete !== null) return setShown(incomplete);
    if (risky.length && !confirmed) return setChanging(risky);
    save.mutate({
      name,
      contract_version: service?.contract_version ?? null,
      source: read.source,
      exposed,
      personal: marks,
      sender: sender.trim() || null,
      reception: receptionOf(draft),
      versioning: versioningInput(versioning),
      identifiers: inputsOf(identifiers),
      retention: retentionInput(retention),
      confirmed: recalculates,
      version: service?.version ?? null,
    });
  };
  const nameProblem = problemOf(copied ? copy.error : save.error, "name");
  const isTold =
    nameProblem !== null ||
    isToldInReception(save.error) ||
    ["version_name", "retention"].some((field) => problemOf(save.error, field) !== null) ||
    isRefused(save.error, "retention_confirm");
  const several = (service?.versions.length ?? 0) > 1;

  return (
    <section className="card stack">
      <h2>{service ? service.name : texts.add}</h2>
      {latest && <Receiver service={latest} />}
      <SettingsLockNote />
      {latest && onVersion && (
        <Versions service={latest} contracts={contracts} changed={changed} onChanged={onVersion} />
      )}
      {waiting && <WaitingTransactions waiting={waiting} />}
      <form
        ref={toSave}
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          submit(false);
        }}
      >
        <TextInput
          label={texts.name}
          required
          autoComplete="off"
          placeholder={texts.example}
          value={name}
          onChange={setName}
          error={nameProblem}
        />
        {(several || service?.version_source) && (
          <VersioningFields
            value={versioning}
            onChange={setVersioning}
            several={several}
            error={save.error}
          />
        )}
        {several && <h3>{texts.versions.contractOf(service!.contract_version)}</h3>}
        <SourceChoice
          from={from}
          onFrom={(value) => {
            setFrom(value);
            setUnread(false);
          }}
          url={url}
          onUrl={(value) => {
            setUrl(value);
            setUnread(false);
          }}
          contracts={contracts}
          chosen={matches && read.source.from === "space" ? read.source.contract_id : null}
          unread={unread}
          onRead={show}
        />
        {offers && !copied && (
          <Proposal
            offers={offers}
            onAccept={(offer) => setCopying(accepted(offer, sender))}
            onRefuse={refuse}
          />
        )}
        <ErrorNote error={recognised.error} />
        {copied && (
          <Copy
            value={copied}
            onChange={setCopying}
            onRefuse={refuse}
            error={copy.error}
            busy={copy.isPending}
          />
        )}
        {!copied && (
          <>
            {matches && (
              <Contract
                {...{ read, exposed, marks, lost, shown, missing }}
                service={service}
                drafts={identifiers}
                error={save.error}
                onDraft={(method, now) => {
                  setIdentifiers({ ...identifiers, [method]: now });
                  setMissing(null);
                }}
                heading={heading}
                onShown={(method) => {
                  setShown(method);
                  // On a phone, it is further down.
                  requestAnimationFrame(() => heading.current?.scrollIntoView({ block: "nearest" }));
                }}
                onExposed={(method, now) =>
                  setExposed(now ? [...exposed, method] : exposed.filter((one) => one !== method))
                }
                onMarks={setMarks}
              />
            )}
            <Reception
              {...{ sender, draft }}
              onSender={setSender}
              onDraft={setDraft}
              contractKey={service?.contract_key ?? null}
              error={save.error}
            />
            <RetentionFields
              value={retention}
              onChange={setRetention}
              max={limit.max_days}
              error={save.error}
            />
            {!isTold && <ErrorNote error={save.error} />}
            <div className="row apart">
              <div className="row">
                <Button type="submit" primary locked={locked} busy={save.isPending}>
                  {t.common.save}
                </Button>
                <LinkButton to={path(PAGE)}>{t.common.cancel}</LinkButton>
              </div>
              {service && (
                <Button writes locked={locked} onClick={() => setDeleting(true)}>
                  {texts.askDeletion}
                </Button>
              )}
            </div>
          </>
        )}
      </form>
      {changing && service && (
        <Dialog title={texts.identifier.changing} onClose={() => setChanging(null)}>
          <p>
            {changing.every((method) => service.received.includes(method))
              ? texts.identifier.changes(list(changing))
              : texts.identifier.mayChange(list(changing))}
          </p>
          <p>{texts.identifier.consequence}</p>
          <div className="row">
            <Button onClick={() => setChanging(null)}>{t.common.cancel}</Button>
            <Button primary busy={save.isPending} onClick={() => submit(true)}>
              {texts.identifier.saveAnyway}
            </Button>
          </div>
        </Dialog>
      )}
      {touched && (
        <RetentionConfirm
          messages={touched}
          busy={save.isPending}
          onConfirm={() => submit(true, true)}
          onClose={() => setTouched(null)}
        />
      )}
      {deleting && service && (
        <Deletion
          service={service}
          onClose={() => setDeleting(false)}
          onDeleted={unsaved.release}
          onDone={back}
        />
      )}
      {unsaved.dialog}
    </section>
  );
}

function Contract({
  read: { contract },
  exposed,
  marks,
  lost,
  shown,
  service,
  drafts,
  error,
  missing,
  heading,
  onShown,
  onExposed,
  onMarks,
  onDraft,
}: {
  read: Read;
  exposed: string[];
  marks: Marks;
  lost: string[];
  shown: string | null;
  service: WebhookServiceView | undefined;
  /** How the messages of each method are identified. */
  drafts: Record<string, IdentifierDraft>;
  error: unknown;
  missing: string | null;
  heading: React.Ref<HTMLHeadingElement>;
  onShown: (method: string) => void;
  onExposed: (method: string, exposed: boolean) => void;
  onMarks: (marks: Marks) => void;
  onDraft: (method: string, draft: IdentifierDraft) => void;
}) {
  const texts = t.webhooks;
  const { methods, reserved } = contract;
  // The newest of two versions: nobody looked yet at what the other one does not have.
  const [first, last] = service?.comparison ? service.versions : [];
  const former = last && last.name === service!.contract_version ? first!.name : null;
  return (
    <>
      {lost.length > 0 && (
        <output className="banner warm">
          <span>{texts.lost(list(lost))}</span>
        </output>
      )}
      {reserved.length > 0 && (
        <div className="banner warm">
          <div>
            {texts.reserved}
            <ul>
              {reserved.map(({ method, field }) => (
                <li key={`${method} ${field}`}>
                  <code>{field}</code> ({method})
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}
      <div className="columns">
        <section className="narrow webhook-methods">
          <h3>{texts.methods}</h3>
          <ul>
            {methods.map(({ name }) => (
              <li key={name} className={name === shown ? "shown" : undefined}>
                <input
                  type="checkbox"
                  aria-label={texts.expose(name)}
                  checked={exposed.includes(name)}
                  onChange={(event) => onExposed(name, event.target.checked)}
                />
                <button
                  type="button"
                  aria-label={texts.structure(name)}
                  aria-current={name === shown || undefined}
                  onClick={() => onShown(name)}
                >
                  {name}
                </button>
              </li>
            ))}
          </ul>
          <p className="muted" aria-live="polite">
            {texts.count(exposed.length, methods.length)}
          </p>
        </section>
        <div className="wide stack">
          {shown !== null && (
            <>
              <Structure
                {...{ contract, marks, onMarks, heading }}
                method={shown}
                fresh={former ? freshIn(service!.comparison, shown) : null}
                former={former}
              />
              <Identifier
                key={shown}
                {...{ contract, marks, error }}
                method={shown}
                draft={drafts[shown]}
                onDraft={(draft) => onDraft(shown, draft)}
                saved={service?.identifiers[shown]}
                service={service?.received.includes(shown) ? service : null}
                missing={missing === shown}
              />
            </>
          )}
        </div>
      </div>
    </>
  );
}

function Deletion({
  service: { id, name },
  onClose,
  onDeleted,
  onDone,
}: {
  service: WebhookServiceView;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.webhooks;
  const { api } = useTenant();
  const refresh = useRefreshWebhooks();
  const remove = useAction({
    mutationFn: () => api<void>("DELETE", `/webhooks/services/${id}`),
    onSuccess: () => {
      onDeleted();
      // Not waited for: this very page would ask for what is gone.
      void refresh();
    },
    onDone,
  });
  return (
    <Dialog title={t.common.deleting(name)} onClose={onClose}>
      <p>{texts.deletes}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.delete}
        </Button>
      </div>
    </Dialog>
  );
}

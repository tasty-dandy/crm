import { type ReactNode, useRef, useState } from "react";
import { useParams } from "react-router";
import { ApiError } from "../../api/error.ts";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { WebhookContractRow } from "../../api/types/WebhookContractRow.ts";
import type { WebhookContractView } from "../../api/types/WebhookContractView.ts";
import type { WebhookReading } from "../../api/types/WebhookReading.ts";
import type { WebhookServiceInput } from "../../api/types/WebhookServiceInput.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import type { WebhookSource } from "../../api/types/WebhookSource.ts";
import { useAction } from "../../api/useAction.ts";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, problemOf } from "../../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Radios,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { Deposit, Refusal } from "./Deposit.tsx";
import { draftOf, receptionOf, sameReception } from "./reception.ts";
import { isToldInReception, Reception } from "./Reception.tsx";
import { Receiver } from "./Receiver.tsx";
import { PAGE, servicePage, useRefreshWebhooks, useWebhooks, useWebhookService } from "./queries.ts";
import { Structure } from "./Structure.tsx";
import { carried, type Marks, sameMarks } from "./structure.ts";
import "./webhooks.css";

export function NewWebhookService() {
  usePageTitle(t.webhooks.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? (
    <WithContracts>{(contracts) => <Form contracts={contracts} />}</WithContracts>
  ) : null;
}

export function WebhookServicePage() {
  usePageTitle(t.webhooks.title);
  const { id } = useParams();
  const { tenant } = useTenant();
  return tenant.is_admin ? <Known key={id} id={id!} /> : null;
}

function Known({ id }: { id: string }) {
  const { data, error, refetch } = useWebhookService(id);
  if (data) {
    return (
      <WithContracts>{(contracts) => <Form service={data} contracts={contracts} />}</WithContracts>
    );
  }
  return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
}

function WithContracts({ children }: { children: (contracts: WebhookContractRow[]) => ReactNode }) {
  const { data, error, refetch } = useWebhooks();
  if (data) return children(data.contracts);
  return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
}

/** The contract on the screen, and where it comes from. */
interface Read {
  contract: WebhookContract;
  source: WebhookSource;
}

type From = WebhookSource["from"];

const sourceOf = ({ url, contract_id }: WebhookServiceView): WebhookSource =>
  url === null ? { from: "space", contract_id } : { from: "address", url, files: null };

function Form({
  service: latest,
  contracts,
}: {
  service?: WebhookServiceView;
  contracts: WebhookContractRow[];
}) {
  const texts = t.webhooks;
  const { api, path } = useTenant();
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
  const [lost, setLost] = useState<string[]>([]);
  const [shown, setShown] = useState(service?.contract.methods[0]?.name ?? null);
  const [sender, setSender] = useState(service?.sender ?? "");
  const [draft, setDraft] = useState(() => draftOf(service));
  const [deleting, setDeleting] = useState(false);
  /** What is typed above is not what is shown below. */
  const [unread, setUnread] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);

  const show = (contract: WebhookContract, source: WebhookSource) => {
    const kept = carried(contract, exposed, marks);
    setRead({ contract, source });
    setExposed(kept.exposed);
    setMarks(kept.marks);
    setLost(kept.lost);
    setUnread(false);
    if (!contract.methods.some((method) => method.name === shown)) {
      setShown(contract.methods[0]!.name);
    }
  };
  const fetched = useAction({
    mutationFn: () => api<WebhookReading>("POST", "/webhooks/read", { url }),
    onDone: ({ url: place, files, contract }) => {
      setUrl(place);
      show(contract, { from: "address", url: place, files });
    },
  });
  const chosen = useAction({
    mutationFn: (id: string) => api<WebhookContractView>("GET", `/webhooks/contracts/${id}`),
    onDone: ({ id, contract }) => show(contract, { from: "space", contract_id: id }),
  });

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
      sender !== service.sender ||
      !sameReception(draft, draftOf(service))
    : Boolean(name || url || read || sender) || !sameReception(draft, draftOf());
  const unsaved = useUnsavedChanges(changed, toSave);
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
    onDone: ({ id }) => (service ? back() : unsaved.leave(path(servicePage(id)), { replace: true })),
  });
  const submit = () => {
    if (locked || save.isPending) return;
    if (!read || !matches) return setUnread(true);
    save.mutate({
      name,
      source: read.source,
      exposed,
      personal: marks,
      sender: sender.trim() || null,
      reception: receptionOf(draft),
      version: service?.version ?? null,
    });
  };
  const nameProblem = problemOf(save.error, "name");
  const readError = from === "address" ? fetched.error : chosen.error;
  // What is wrong with what was typed is told beside it, the rest in a note of its own.
  const typed = readError instanceof ApiError && readError.reason?.reason === "contract_address";

  return (
    <section className="card stack">
      <h2>{service ? service.name : texts.add}</h2>
      {latest && <Receiver service={latest} />}
      <SettingsLockNote />
      <form
        ref={toSave}
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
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
        <div className="webhook-source">
          <Radios<From>
            label={texts.from}
            value={from}
            onChange={(value) => {
              setFrom(value);
              setUnread(false);
            }}
            options={[
              { value: "address", label: texts.address },
              { value: "space", label: texts.space },
            ]}
          />
        </div>
        {from === "address" ? (
          <div className="webhook-address">
            <TextInput
              label={texts.contractAddress}
              type="url"
              inputMode="url"
              autoComplete="off"
              placeholder="https://boutique.example/openapi.json"
              value={url}
              onChange={(value) => {
                setUrl(value);
                setUnread(false);
              }}
              onKeyDown={(event) => {
                // Here, it reads rather than saves.
                if (event.key !== "Enter") return;
                event.preventDefault();
                if (url.trim()) fetched.mutate();
              }}
              error={unread ? t.reasons.contract_not_read : typed ? messageOf(readError) : null}
            />
            <Button busy={fetched.isPending} idle={!url.trim()} onClick={() => fetched.mutate()}>
              {fetched.isPending ? texts.reading : texts.read}
            </Button>
          </div>
        ) : (
          <>
            {contracts.length > 0 && (
              <Select
                label={texts.contract}
                value={
                  chosen.isPending
                    ? chosen.variables
                    : matches && read.source.from === "space"
                      ? read.source.contract_id
                      : ""
                }
                onChange={(id) => {
                  setUnread(false);
                  if (id) chosen.mutate(id);
                }}
                options={[
                  { value: "", label: texts.choose },
                  ...contracts.map(({ id, name: file }) => ({ value: id, label: file })),
                ]}
                error={unread ? texts.chooseFirst : null}
              />
            )}
            {!contracts.length && (
              <p className={unread ? "error" : "muted"} role={unread ? "alert" : undefined}>
                {texts.emptySpace}
              </p>
            )}
            <Deposit
              onDone={({ id, contract }) => show(contract, { from: "space", contract_id: id })}
            />
          </>
        )}
        {readError && !typed && <Refusal>{messageOf(readError)}</Refusal>}
        {matches && (
          <Contract
            {...{ read, exposed, marks, lost, shown }}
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
        {!nameProblem && !isToldInReception(save.error) && <ErrorNote error={save.error} />}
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
      </form>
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
  heading,
  onShown,
  onExposed,
  onMarks,
}: {
  read: Read;
  exposed: string[];
  marks: Marks;
  lost: string[];
  shown: string | null;
  heading: React.Ref<HTMLHeadingElement>;
  onShown: (method: string) => void;
  onExposed: (method: string, exposed: boolean) => void;
  onMarks: (marks: Marks) => void;
}) {
  const texts = t.webhooks;
  const { methods, reserved } = contract;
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
        <div className="wide">
          {shown !== null && (
            <Structure contract={contract} method={shown} {...{ marks, onMarks, heading }} />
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

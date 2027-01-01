/** The versions of the contract of a service: both are taken while the sender changes, then one goes. */
import { type ReactNode, useId, useState } from "react";
import { Link } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { TransactionReview } from "../../api/types/TransactionReview.ts";
import type { WebhookComparison } from "../../api/types/WebhookComparison.ts";
import type { WebhookContractRow } from "../../api/types/WebhookContractRow.ts";
import type { WebhookMethodSource } from "../../api/types/WebhookMethodSource.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import type { WebhookSource } from "../../api/types/WebhookSource.ts";
import type { WebhookUnknownVersion } from "../../api/types/WebhookUnknownVersion.ts";
import type { WebhookVersionAction } from "../../api/types/WebhookVersionAction.ts";
import type { WebhookVersionView } from "../../api/types/WebhookVersionView.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button, Dialog, ErrorNote, Select, TextInput } from "../../ui/controls.tsx";
import { list, moment } from "../../ui/format.ts";
import { transactionPath } from "../transactions/address.ts";
import { useTransactionReviews, useTransactions } from "../transactions/queries.ts";
import { useVersionChange, versionPage } from "./queries.ts";
import { type From, SourceChoice } from "./Source.tsx";
import { type Line, linesOf, type Look, statesOf, type Versioning } from "./versions.ts";

type VersionAction = Action<WebhookVersionAction>;
type Asked =
  | { what: "add" }
  | { what: "remove"; version: WebhookVersionView }
  | { what: "copy"; action: VersionAction; from: string };

export function Versions({
  service,
  contracts,
  changed,
  onChanged,
}: {
  service: WebhookServiceView;
  contracts: WebhookContractRow[];
  /** Something is typed on this page, that a change here would lose. */
  changed: boolean;
  /** `version`: the one to look at then. */
  onChanged: (version: string) => void;
}) {
  const texts = t.webhooks.versions;
  const { path } = useTenant();
  const title = useId();
  const [asked, setAsked] = useState<Asked | null>(null);
  const transactions = useTransactions().data;
  const reviews = useTransactionReviews().data;
  const { versions, comparison, add_version: add } = service;
  const newest = versions.at(-1)!;
  const several = versions.length > 1;
  const counted = (version: string) =>
    statesOf(service.id, version, transactions ?? [], reviews ?? [])
      .map(([state, count]) => texts.states[state](count))
      .join(", ");
  const copied = (reviews ?? []).filter(
    (one) => one.service_id === service.id && one.contract_version === newest.name,
  );
  const close = () => setAsked(null);
  const done = (version: string) => {
    close();
    onChanged(version);
  };
  return (
    <section className="stack tight webhook-versions" aria-labelledby={title}>
      <h3 id={title}>{several ? texts.two : texts.one}</h3>
      <div className="table-card">
        <table aria-labelledby={title}>
          <thead>
            <tr>
              <th scope="col">{texts.version}</th>
              <th scope="col">{texts.state}</th>
              <th scope="col">{texts.last}</th>
              <th scope="col">{texts.transactions}</th>
              {several && (
                <th scope="col">
                  <span className="visually-hidden">{t.common.actions}</span>
                </th>
              )}
            </tr>
          </thead>
          <tbody>
            {versions.map((version) => {
              const { name, given, accepted, last_received: last, remove } = version;
              const shown = name === service.contract_version;
              return (
                <tr key={name}>
                  <td data-label={texts.version}>
                    {several && !shown && !changed ? (
                      <Link to={path(versionPage(service.id, name))} aria-label={texts.see(name)}>
                        {name}
                      </Link>
                    ) : (
                      <strong>{name}</strong>
                    )}
                    {several && shown && <span className="muted"> {texts.shown}</span>}
                    {given && <span className="muted webhook-given">{texts.given(given)}</span>}
                  </td>
                  <td data-label={texts.state}>
                    <span className={`chip ${accepted ? "customer" : "inactive"}`}>
                      {accepted ? texts.accepted : texts.prepared}
                    </span>
                  </td>
                  <td data-label={texts.last}>{last ? moment(last) : texts.noMessage}</td>
                  <td data-label={texts.transactions}>{counted(name) || texts.noTransaction}</td>
                  {several && (
                    <td>
                      <Button
                        idle={remove.off !== null || changed}
                        aria-label={texts.removeThis(name)}
                        onClick={() => setAsked({ what: "remove", version })}
                      >
                        {ownName(remove.names)}
                      </Button>
                    </td>
                  )}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <div className="row">
        <Button idle={add.off !== null || changed} onClick={() => setAsked({ what: "add" })}>
          {ownName(add.names)}
        </Button>
        {(add.off || changed) && (
          <span className="muted">
            {changed ? texts.saveFirst : textOf(add.off as Reason)}
          </span>
        )}
      </div>
      {several && comparison && (
        <Changes
          service={service}
          comparison={comparison}
          reviews={copied}
          version={newest}
          changed={changed}
          onCopy={(action, from) => setAsked({ what: "copy", action, from })}
        />
      )}
      {/* They come from another service. */}
      {!several && <ToLookAt reviews={copied} />}
      {asked?.what === "add" && (
        <Adding service={service} contracts={contracts} onClose={close} onDone={done} />
      )}
      {asked?.what === "remove" && (
        <Removal
          service={service}
          version={asked.version}
          onClose={close}
          onDone={() => done(versions.find(({ name }) => name !== asked.version.name)!.name)}
        />
      )}
      {asked?.what === "copy" && (
        <Copying
          service={service}
          action={asked.action}
          from={asked.from}
          taken={(transactions ?? [])
            .filter((one) => one.service_id === service.id && one.contract_version === newest.name)
            .map(({ method }) => method)}
          onClose={close}
          onDone={() => done(newest.name)}
        />
      )}
    </section>
  );
}

const LOOKS: Record<Look, string> = { removed: "grave", added: "customer", changed: "prospect" };

export function ChangeList({
  comparison,
  after,
}: {
  comparison: WebhookComparison;
  /** What can be done about a line. */
  after?: (line: Line) => ReactNode;
}) {
  const texts = t.webhooks.versions;
  return (
    <>
      <ul className="webhook-changes">
        {linesOf(comparison).map((line) => (
          <li key={line.key}>
            <span className={`chip ${LOOKS[line.look]}`}>{texts.looks[line.look]}</span>
            <span>
              {line.method && `${texts.method} `}
              {line.name ? <code>{line.name}</code> : texts.whole}
              {line.about && ` ${line.about}`}
            </span>
            {after?.(line)}
          </li>
        ))}
      </ul>
      {comparison.more && <p className="muted">{texts.more}</p>}
    </>
  );
}

/** What the newest version changes, and what someone has to do for it. */
function Changes({
  service,
  comparison,
  reviews,
  version,
  changed,
  onCopy,
}: {
  service: WebhookServiceView;
  comparison: WebhookComparison;
  reviews: TransactionReview[];
  version: WebhookVersionView;
  changed: boolean;
  onCopy: (action: VersionAction, from: string) => void;
}) {
  const texts = t.webhooks.versions;
  const former = service.versions[0]!;
  const copy = version.copy_method;
  // What the former one does with a method that is gone: it may only have another name.
  const lost = comparison.removed.filter((method) => former.exposed.includes(method));
  return (
    <section className="stack tight" aria-label={texts.changes(version.name)}>
      <h3>{texts.changes(version.name)}</h3>
      <ChangeList
        comparison={comparison}
        after={(line) =>
          copy &&
          line.method &&
          lost.includes(line.name) && (
            <Button
              idle={copy.off !== null || changed}
              aria-label={texts.copyOf(line.name)}
              onClick={() => onCopy(copy, line.name)}
            >
              {ownName(copy.names)}
            </Button>
          )
        }
      />
      {lost.length > 0 && <p className="muted">{texts.renamed(former.name, version.name)}</p>}
      <ToLookAt reviews={reviews} />
    </section>
  );
}

/** The copied transactions that wait for someone, and why. */
function ToLookAt({ reviews }: { reviews: TransactionReview[] }) {
  const texts = t.webhooks.versions;
  const { path } = useTenant();
  const waiting = reviews.filter(({ state }) => state !== "ready");
  if (!waiting.length) return null;
  return (
    <div className="banner warm">
      <ul>
        {waiting.map(({ id, method, state, notes }) => {
          const fields = [
            ...new Set(
              notes.flatMap((note) =>
                note.why === "removed" || note.why === "type" ? [note.field] : [],
              ),
            ),
          ];
          return (
            <li key={id}>
              <Link to={path(transactionPath(id))}>{method}</Link>
              {t.common.colon}
              {state === "review" ? texts.toReview(list(fields)) : texts.toCheck}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function Adding({
  service,
  contracts,
  onClose,
  onDone,
}: {
  service: WebhookServiceView;
  contracts: WebhookContractRow[];
  onClose: () => void;
  onDone: (version: string) => void;
}) {
  const texts = t.webhooks.versions;
  const { api, perform } = useTenant();
  const { add_version: action, versions, id } = service;
  const [from, setFrom] = useState<From>(service.url === null ? "space" : "address");
  const [url, setUrl] = useState(service.url ?? "");
  const [source, setSource] = useState<WebhookSource | null>(null);
  const compared = useAction({
    mutationFn: (source: WebhookSource) =>
      api<WebhookComparison>("POST", `/webhooks/services/${id}/versions/compare`, { source }),
  });
  const add = useVersionChange(
    (source: WebhookSource) =>
      perform<WebhookServiceView>(action, "POST", `/webhooks/services/${id}/versions`, {
        source,
        version: service.version,
      }),
    ({ contract_version }) => onDone(contract_version),
  );
  const forget = () => {
    setSource(null);
    compared.reset();
    add.reset();
  };
  const found = source && compared.data;
  const newest = versions.at(-1)!.name;
  return (
    <Dialog title={ownName(action.names)} onClose={onClose}>
      <p>{texts.addHelp(newest)}</p>
      <SourceChoice
        from={from}
        onFrom={(next) => {
          setFrom(next);
          forget();
        }}
        url={url}
        onUrl={(next) => {
          setUrl(next);
          forget();
        }}
        contracts={contracts}
        chosen={source?.from === "space" ? source.contract_id : null}
        unread={false}
        onRead={(_, next) => {
          setSource(next);
          add.reset();
          compared.mutate(next);
        }}
      />
      <div aria-live="polite" className="stack tight">
        {compared.isPending && <p className="muted">{t.webhooks.reading}</p>}
        {found &&
          (found.same ? (
            <p className="banner info">{texts.same(newest)}</p>
          ) : (
            <>
              <strong>{texts.changesFrom(newest)}</strong>
              <ChangeList comparison={found} />
            </>
          ))}
      </div>
      <ErrorNote error={compared.error ?? add.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button
          primary
          idle={!found || found.same}
          busy={add.isPending}
          onClick={() => source && add.mutate(source)}
        >
          {texts.confirmAdd}
        </Button>
      </div>
    </Dialog>
  );
}

function Removal({
  service: { id, versions, version: read },
  version: { name, last_received: last, errors, remove: action },
  onClose,
  onDone,
}: {
  service: WebhookServiceView;
  version: WebhookVersionView;
  onClose: () => void;
  onDone: () => void;
}) {
  const texts = t.webhooks.versions;
  const { perform } = useTenant();
  const other = versions.find((one) => one.name !== name)!.name;
  const remove = useVersionChange(
    () =>
      perform<void>(action, "DELETE", `/webhooks/services/${id}/versions/${name}`, { version: read }),
    onDone,
  );
  return (
    <Dialog title={t.common.deleting(name)} onClose={onClose}>
      <p>{texts.onlyOther(other)}</p>
      <p>{last ? texts.lastOf(name, moment(last)) : texts.neverOf(name)}</p>
      {errors > 0 ? (
        <p className="banner warm">{texts.errors(errors)}</p>
      ) : (
        <p>{texts.noError}</p>
      )}
      <p>{texts.takesAway(name)}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.removeThis(name)}
        </Button>
      </div>
    </Dialog>
  );
}

/** A method that the newest version calls otherwise: someone says which one it is. */
function Copying({
  service,
  action,
  from,
  taken,
  onClose,
  onDone,
}: {
  service: WebhookServiceView;
  action: VersionAction;
  from: string;
  /** Its methods that already have a transaction. */
  taken: string[];
  onClose: () => void;
  onDone: () => void;
}) {
  const texts = t.webhooks.versions;
  const { perform } = useTenant();
  const { id, versions, comparison, version } = service;
  const newest = versions.at(-1)!;
  // Those that are new first: one of them is most likely the same under another name.
  const added = comparison?.added ?? [];
  const offered = [...added, ...newest.exposed.filter((name) => !added.includes(name))].filter(
    (name) => !taken.includes(name),
  );
  const [to, setTo] = useState("");
  const copy = useVersionChange(
    () =>
      perform<WebhookServiceView>(
        action,
        "POST",
        `/webhooks/services/${id}/versions/${newest.name}/methods`,
        { from, to, version },
      ),
    onDone,
  );
  const problem = problemOf(copy.error, "to");
  return (
    <Dialog title={texts.copyOf(from)} onClose={onClose}>
      {offered.length > 0 ? (
        <>
          <p>{texts.copyHelp}</p>
          <Select
            label={texts.copyTo(newest.name)}
            value={to}
            onChange={setTo}
            options={[
              { value: "", label: texts.chooseMethod },
              ...offered.map((name) => ({ value: name, label: name })),
            ]}
            error={problem}
          />
        </>
      ) : (
        <p>{texts.nowhere(newest.name)}</p>
      )}
      {!problem && <ErrorNote error={copy.error} />}
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        {offered.length > 0 && (
          <Button primary idle={!to} busy={copy.isPending} onClick={() => copy.mutate()}>
            {ownName(action.names)}
          </Button>
        )}
      </div>
    </Dialog>
  );
}

/** Where the messages tell their version, and what to do when nobody knows it. */
export function VersioningFields({
  value,
  onChange,
  several,
  error,
}: {
  value: Versioning;
  onChange: (value: Versioning) => void;
  /** With a single one, there is nothing to choose between. */
  several: boolean;
  error: unknown;
}) {
  const texts = t.webhooks.versions;
  const { source, name, unknown } = value;
  return (
    <section className="stack tight" aria-label={texts.recognise}>
      <h3>{texts.recognise}</h3>
      <div className="webhook-pair">
        <Select
          label={texts.where}
          help={texts.whereHelp}
          value={source}
          onChange={(next) => onChange({ ...value, source: next as WebhookMethodSource | "" })}
          options={[
            { value: "", label: texts.nowhereTold },
            { value: "field", label: t.webhooks.methodSources.field },
            { value: "header", label: t.webhooks.methodSources.header },
          ]}
        />
        {source && (
          <TextInput
            label={source === "header" ? texts.header : texts.field}
            required
            autoComplete="off"
            spellCheck={false}
            autoCapitalize="off"
            placeholder={source === "header" ? "X-Version" : "version"}
            value={name}
            onChange={(next) => onChange({ ...value, name: next })}
            error={problemOf(error, "version_name")}
          />
        )}
      </div>
      {several && (
        <Select
          label={texts.unknown}
          help={texts.unknownHelp}
          value={unknown}
          onChange={(next) => onChange({ ...value, unknown: next as WebhookUnknownVersion })}
          options={(["error", "oldest", "newest"] as const).map((policy) => ({
            value: policy,
            label: texts.policies[policy],
          }))}
        />
      )}
    </section>
  );
}

/** All the messages about the same thing, in the order that they came, and how to unblock them. */
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useContext, useState } from "react";
import { Link, useParams } from "react-router";
import { ApiError } from "../api/error.ts";
import type { Action } from "../api/types/Action.ts";
import type { BlockageAction } from "../api/types/BlockageAction.ts";
import type { MessageQueue } from "../api/types/MessageQueue.ts";
import type { MessageState } from "../api/types/MessageState.ts";
import type { QueuedMessage } from "../api/types/QueuedMessage.ts";
import type { Replayed } from "../api/types/Replayed.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import type { Reason } from "../i18n/words.ts";
import { BackLink, Button, Dialog, ErrorNote, LinkButton, LoadFailure, Loading } from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { BLOCKAGES, LOOK_AGAIN, useBlockageKey, useRecount, useRefreshBlockages } from "./blockages.ts";
import { type AskedFor, outcomeOf, whenOf } from "./outcomes.ts";
import { useServiceName } from "./Blockages.tsx";
import { lookOf } from "./events.ts";
import { IncomingProblem } from "./IncomingProblem.tsx";
import { EventViews } from "./Journal.tsx";
import { Modules } from "./module.ts";
import { useTenant } from "./tenant.ts";

const LOOKS: Record<MessageState, string> = {
  processed: "customer",
  error: "stop",
  abandoned: "inactive",
  processing: "inactive",
  waiting: "prospect",
  nothing: "inactive",
};

type MessageAction = Action<BlockageAction> & { key: AskedFor["what"] };
const isOfMessage = (action: Action<BlockageAction>): action is MessageAction =>
  action.key === "replay" || action.key === "abandon";

/** An action on a message. */
interface Asking {
  action: MessageAction;
  message: QueuedMessage;
}

export function BlockedQueue() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <EventViews>
      <BackLink to={path(BLOCKAGES)}>{t.blockages.all}</BackLink>
      <Queue key={id} id={id!} />
    </EventViews>
  );
}

function Queue({ id }: { id: string }) {
  const texts = t.blockages;
  const { tenant, api, path, perform } = useTenant();
  const modules = useContext(Modules);
  const nameOf = useServiceName();
  const refresh = useRefreshBlockages();
  const recount = useRecount();
  const [asked, setAsked] = useState<AskedFor | null>(null);
  const [confirming, setConfirming] = useState<Asking | null>(null);
  const found = useQuery({
    queryKey: [...useBlockageKey(), "one", id],
    queryFn: async () => {
      const now = await api<MessageQueue>("GET", `/events/blockages/${encodeURIComponent(id)}`);
      if (!now.messages.some((one) => one.state === "processing")) void recount();
      return now;
    },
    refetchOnMount: "always",
    refetchInterval: ({ state }) =>
      (asked && state.data && outcomeOf(asked, state.data, state.dataUpdatedAt).is === "busy") ||
      state.data?.messages.some((one) => one.state === "processing")
        ? 1000
        : LOOK_AGAIN,
  });
  const queue = found.data;
  const act = useAction({
    mutationFn: async ({ action, message }: Asking) => {
      if (action.key === "replay") {
        await perform<Replayed>(action, "POST", "/events/blockages/replay", { ids: [message.id] });
      } else await perform<void>(action, "POST", `/events/blockages/${message.id}/abandon`);
    },
    onSuccess: async (_, { action: { key: what }, message }) => {
      const after = queue!.messages.slice(queue!.messages.indexOf(message) + 1);
      const next = after.filter(({ state }) => state === "waiting").map((one) => one.id);
      setAsked({ id: message.id, what, frees: message.frees, next, at: Date.now() });
      await refresh();
    },
    // Someone else did something just before.
    onError: () => void refresh(),
    onSettled: () => setConfirming(null),
  });
  if (!queue) {
    if (found.error instanceof ApiError && [404, 422].includes(found.error.status)) {
      return <h2>{texts.unknown}</h2>;
    }
    return found.error ? <LoadFailure error={found.error} retry={() => void found.refetch()} /> : <Loading />;
  }
  const service = nameOf(queue.service_id, queue.sender);
  const object = queue.object_names ? ownName(queue.object_names) : queue.object;
  const when = whenOf(queue.messages);
  const toRecord = queue.record && queue.object && lookOf(queue.object, modules).path?.(queue.record.id);
  const ask = (asking: Asking) => {
    act.reset();
    if (asking.action.key === "abandon" || asking.message.overtaken) setConfirming(asking);
    else act.mutate(asking);
  };
  return (
    <div className="stack">
      <div className="row apart">
        <h2>
          {object && `${object} `}
          <span className="event-identifier">{queue.identifier ?? texts.noIdentifier}</span>
          {` · ${service}`}{" "}
          {queue.personal && queue.identifier && <span className="chip to-change">{t.webhooks.personal}</span>}
        </h2>
        {toRecord && <LinkButton to={path(toRecord)}>{texts.openRecord}</LinkButton>}
      </div>
      {asked && <Told asked={asked} queue={queue} read={found.dataUpdatedAt} when={when} locked={tenant.records_locked} />}
      <ErrorNote error={act.error} />
      {queue.older > 0 && <p className="muted">{texts.older(queue.older)}</p>}
      <div className="card table-card">
        <table aria-label={t.journal.message}>
          <thead>
            <tr>
              <th scope="col">{texts.received}</th>
              <th scope="col">{t.journal.method}</th>
              <th scope="col">{texts.state}</th>
            </tr>
          </thead>
          <tbody>
            {queue.messages.map((message) => (
              <tr key={message.id}>
                <th scope="row">
                  <Link
                    to={path(`reglages/evenements/${message.id}`)}
                    aria-label={texts.open(when(message.received_at))}
                  >
                    <time dateTime={message.received_at}>{moment(message.received_at)}</time>
                  </Link>
                </th>
                <td data-label={t.journal.method}>{message.method ?? texts.unknownMethod}</td>
                <td data-label={texts.state}>
                  <State message={message} when={when}>
                    <Actions
                      message={message}
                      running={act.isPending && act.variables.message.id === message.id ? act.variables.action.key : null}
                      ask={ask}
                    />
                  </State>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {queue.newer > 0 && <p className="muted">{texts.newer(queue.newer)}</p>}
      {confirming && (
        <Dialog
          title={
            confirming.action.key === "abandon"
              ? texts.abandonTitle(when(confirming.message.received_at))
              : texts.overtakenTitle
          }
          onClose={() => setConfirming(null)}
        >
          {confirming.action.key === "abandon" ? (
            <>
              <p>
                {texts.abandonHelp} {texts.frees(confirming.message.frees)}
              </p>
              <p>{texts.lost}</p>
            </>
          ) : (
            <p>{texts.overtaken}</p>
          )}
          <div className="row">
            <Button danger busy={act.isPending} onClick={() => act.mutate(confirming)}>
              {confirming.action.key === "abandon" ? ownName(confirming.action.names) : texts.anyway}
            </Button>
            <Button onClick={() => setConfirming(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
    </div>
  );
}

/** What the server lets do with a message. */
function Actions({
  message,
  running,
  ask,
}: {
  message: QueuedMessage;
  /** What was just asked for. */
  running: BlockageAction | null;
  ask: (asking: Asking) => void;
}) {
  const shown = message.actions.filter(isOfMessage);
  const off = shown.find((action) => action.off)?.off;
  if (shown.length === 0) return null;
  return (
    <>
      <div className="row">
        {shown.map((action) => (
          <Button
            key={action.key}
            primary={action.key === "replay"}
            idle={action.off !== null}
            busy={running === action.key}
            onClick={() => ask({ action, message })}
          >
            {ownName(action.names)}
          </Button>
        ))}
      </div>
      {off && <p className="muted">{textOf(off as Reason)}</p>}
    </>
  );
}

function State({
  message,
  when,
  children,
}: {
  message: QueuedMessage;
  when: (iso: string) => string;
  children: ReactNode;
}) {
  const texts = t.blockages;
  const { state, error, waits_for, abandoned_at, abandoned_by } = message;
  return (
    <div className="stack tight">
      <span>
        <span className={`chip ${LOOKS[state]}`}>
          {state !== "waiting"
            ? texts.states[state]
            : waits_for
              ? texts.waitsFor(when(waits_for.received_at))
              : t.journal.processing}
        </span>
      </span>
      {error && (
        <ul className="muted">
          <IncomingProblem error={error} stuckOn={message.stuck_on} />
          {state === "abandoned" && abandoned_at && abandoned_by && (
            <li>{texts.abandonedBy(abandoned_by, moment(abandoned_at))}</li>
          )}
        </ul>
      )}
      {children}
    </div>
  );
}

/** What came of what someone asked for. */
function Told({
  asked,
  queue,
  read,
  when,
  locked,
}: {
  asked: AskedFor;
  queue: MessageQueue;
  read: number;
  when: (iso: string) => string;
  locked: boolean;
}) {
  const texts = t.blockages;
  const outcome = outcomeOf(asked, queue, read);
  const message = queue.messages.find(({ id }) => id === asked.id);
  if (!message || outcome.is === "busy") {
    return (
      <output className="banner plain">
        {texts.replaying}
        {locked && ` ${texts.locked}`}
      </output>
    );
  }
  const name = when(message.received_at);
  if (outcome.is === "failed") return <output className="banner grave">{texts.still(name)}</output>;
  const nothing = outcome.is === "done" && outcome.nothing;
  const first = asked.what === "abandon" ? texts.given : nothing ? texts.nothingDone : texts.processed;
  return outcome.is === "stopped" ? (
    <output className="banner grave">{`${first(name)} ${texts.stopped(when(outcome.on), outcome.waiting)}`}</output>
  ) : (
    <output className="banner good">{`${first(name)} ${texts.followed(outcome.followed)}`.trim()}</output>
  );
}

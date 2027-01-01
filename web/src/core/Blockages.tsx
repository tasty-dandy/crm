/** What is blocked, one line for each identifier: the message in error, and how many wait for it. */
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useContext, useState } from "react";
import { Link, useSearchParams } from "react-router";
import type { Action } from "../api/types/Action.ts";
import type { Blockage } from "../api/types/Blockage.ts";
import type { BlockageAction } from "../api/types/BlockageAction.ts";
import type { BlockagePage } from "../api/types/BlockagePage.ts";
import type { Replayed } from "../api/types/Replayed.ts";
import type { ReplayProgress } from "../api/types/ReplayProgress.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import { number, type Reason } from "../i18n/words.ts";
import { SearchBox } from "../modules/records/SearchBox.tsx";
import { useWebhooks } from "../modules/webhooks/queries.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../ui/controls.tsx";
import { moment, since } from "../ui/format.ts";
import { BLOCKAGES, LOOK_AGAIN, MAX, useBlockageKey, useBlockageSummary, useRecount, useRefreshBlockages } from "./blockages.ts";
import { isApart } from "./outcomes.ts";
import { lookOf } from "./events.ts";
import { IncomingProblem } from "./IncomingProblem.tsx";
import { EventViews } from "./Journal.tsx";
import { Modules } from "./module.ts";
import { useTenant } from "./tenant.ts";
import { IconTile } from "../ui/tiles.tsx";

export function Blockages() {
  return (
    <EventViews>
      <Blocked />
    </EventViews>
  );
}

/** Name of each filter in the address, and on the server. */
const FILTERS = { recherche: "search", service: "service", objet: "object" } as const;
type Filter = keyof typeof FILTERS;

/** The names that the services have now: a message only keeps its sender. */
export function useServiceName() {
  const services = useWebhooks().data?.services ?? [];
  return (id: string, sender: string) => services.find((one) => one.id === id)?.name ?? sender;
}

function Blocked() {
  const texts = t.blockages;
  const { tenant, api, perform } = useTenant();
  const key = useBlockageKey();
  const [params, setParams] = useSearchParams();
  const summary = useBlockageSummary().data;
  const nameOf = useServiceName();
  const refresh = useRefreshBlockages();
  const query = new URLSearchParams();
  for (const [name, server] of Object.entries(FILTERS)) {
    const value = params.get(name);
    if (value) query.set(server, value);
  }
  const blocked = useInfiniteQuery({
    queryKey: [...key, "list", query.toString()],
    queryFn: ({ pageParam }) => {
      const page = new URLSearchParams(query);
      if (pageParam) page.set("after", pageParam);
      return api<BlockagePage>("GET", `/events/blockages?${page}`);
    },
    initialPageParam: null as string | null,
    getNextPageParam: ({ blockages }) => (blockages.length === MAX ? blockages.at(-1)!.id : null),
    refetchOnMount: "always",
    refetchInterval: LOOK_AGAIN,
  });

  const recount = useRecount();
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [asked, setAsked] = useState<{ ids: string[]; at: number } | null>(null);
  const [confirming, setConfirming] = useState(false);
  const replay = useAction({
    mutationFn: ({ action, ids }: { action: Action<BlockageAction>; ids: string[] }) =>
      perform<Replayed>(action, "POST", "/events/blockages/replay", { ids }),
    onSuccess: async ({ ids }) => {
      // None: someone else did it just before.
      setAsked(ids.length > 0 ? { ids, at: Date.now() } : null);
      setChosen(new Set());
      await refresh();
    },
    // Someone else did it just before.
    onError: () => void refresh(),
    onSettled: () => setConfirming(false),
  });
  const progress = useQuery({
    // The same ones can be asked for twice.
    queryKey: [...key, "progress", asked],
    queryFn: async () => {
      const now = await api<ReplayProgress>("GET", `/events/blockages/progress?ids=${asked!.ids.join(",")}`);
      if (now.left === 0) void refreshList();
      return now;
    },
    enabled: asked !== null,
    refetchInterval: ({ state }) => (state.data?.left === 0 ? false : 1000),
    staleTime: Infinity,
  });
  const refreshList = () => Promise.all([blocked.refetch(), recount()]);

  const set = (name: Filter, value: string) => {
    setChosen(new Set());
    setParams(
      (current) => {
        if (value) current.set(name, value);
        else current.delete(name);
        return current;
      },
      { replace: name === "recherche" },
    );
  };
  const select = (name: Filter, label: string, any: string, options: [string, string][]) => {
    const value = params.get(name) ?? "";
    // What is no longer blocked still filters.
    const known = !value || options.some(([option]) => option === value);
    return (
      <select aria-label={label} value={value} onChange={(event) => set(name, event.target.value)}>
        <option value="">{any}</option>
        {!known && <option value={value}>{value}</option>}
        {options.map(([option, text]) => (
          <option key={option} value={option}>
            {text}
          </option>
        ))}
      </select>
    );
  };

  const all = blocked.data?.pages.flatMap(({ blockages }) => blockages);
  // Of several pages, one where it is possible is enough.
  const several = (blocked.data?.pages ?? [])
    .flatMap(({ actions }) => actions)
    .filter(({ key }) => key === "replay_selected");
  const selected = several.find(({ off }) => !off) ?? several[0];
  const ready = (all ?? []).filter(canReplay);
  const offered = ready.slice(0, MAX);
  // One that is done meanwhile is not chosen any more.
  const ids = ready.filter(({ id }) => chosen.has(id)).map(({ id }) => id);
  const overtaken = ready.filter((one) => chosen.has(one.id) && one.overtaken).length;
  const choose = (id: string, yes: boolean) => {
    const next = new Set(ids);
    if (yes) next.add(id);
    else next.delete(id);
    setChosen(next);
  };
  const send = () => selected && replay.mutate({ action: selected, ids });
  const blocking = all?.filter((one) => !isApart(one)) ?? [];
  const apart = all?.filter(isApart) ?? [];
  const told = progress.data;
  const lines = { nameOf, chosen: new Set(ids), choose, full: ids.length >= MAX };
  return (
    <>
      <search className="row events-filters">
        <SearchBox
          label={texts.search}
          value={params.get("recherche") ?? ""}
          onChange={(value) => set("recherche", value)}
        />
        {select(
          "service",
          texts.service,
          texts.anyService,
          (summary?.services ?? []).map(({ id, sender }) => [id, nameOf(id, sender)]),
        )}
        {select(
          "objet",
          t.journal.object,
          t.journal.anyObject,
          (summary?.objects ?? []).map(({ name, names }) => [name, names ? ownName(names) : name]),
        )}
      </search>
      {asked &&
        (!told || told.left > 0 ? (
          <output className="banner plain">
            {texts.replaying}
            {tenant.records_locked && ` ${texts.locked}`}
          </output>
        ) : (
          <output className={`banner ${told.failed > 0 ? "grave" : "good"}`}>
            {texts.replayed(told.done, told.failed)}
          </output>
        ))}
      <ErrorNote error={replay.error ?? progress.error} />
      {!all ? (
        blocked.error ? (
          <LoadFailure error={blocked.error} retry={() => void blocked.refetch()} />
        ) : (
          <Loading />
        )
      ) : all.length === 0 ? (
        <div className="card centered">
          <h2>{query.size > 0 ? texts.noMatch : texts.none}</h2>
          <p className="muted">{query.size > 0 ? texts.noMatchHelp : texts.noneHelp}</p>
          {query.size > 0 && <Button onClick={() => setParams({})}>{t.journal.clear}</Button>}
        </div>
      ) : (
        <>
          <div className="row">
            <label className="checkbox">
              <input
                type="checkbox"
                checked={ids.length > 0 && ids.length === offered.length}
                onChange={(event) => setChosen(new Set(event.target.checked ? offered.map(({ id }) => id) : []))}
              />
              {texts.selectAll}
            </label>
            {selected && (
              <Button
                idle={selected.off !== null || ids.length === 0}
                busy={replay.isPending}
                onClick={() => (overtaken > 0 ? setConfirming(true) : send())}
              >
                {ownName(selected.names)}
                {ids.length > 0 && ` (${number(ids.length)})`}
              </Button>
            )}
            {selected?.off && <span className="muted">{textOf(selected.off as Reason)}</span>}
          </div>
          {blocking.length > 0 && (
            <>
              <Lines label={t.blockages.tab(0)} all={blocking} {...lines} />
              <p className="banner info">{texts.others}</p>
            </>
          )}
          {apart.length > 0 && (
            <section className="stack tight" aria-labelledby="blockages-apart">
              <h2 id="blockages-apart">{texts.apart}</h2>
              <p className="muted">{texts.apartHelp}</p>
              <Lines label={texts.apart} all={apart} {...lines} />
            </section>
          )}
        </>
      )}
      {blocked.hasNextPage && (
        <Button busy={blocked.isFetchingNextPage} onClick={() => void blocked.fetchNextPage()}>
          {texts.more}
        </Button>
      )}
      {confirming && (
        <Dialog title={texts.overtakenTitle} onClose={() => setConfirming(false)}>
          <p>{texts.overtakenSome(overtaken)}</p>
          <div className="row">
            <Button danger busy={replay.isPending} onClick={send}>
              {texts.anyway}
            </Button>
            <Button onClick={() => setConfirming(false)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

const canReplay = ({ actions }: Blockage) => actions.some(({ key, off }) => key === "replay" && !off);

function Lines({
  label,
  all,
  nameOf,
  chosen,
  choose,
  full,
}: {
  label: string;
  all: Blockage[];
  nameOf: (id: string, sender: string) => string;
  chosen: ReadonlySet<string>;
  choose: (id: string, yes: boolean) => void;
  /** No more can be asked for at once. */
  full: boolean;
}) {
  const texts = t.blockages;
  const { path } = useTenant();
  const modules = useContext(Modules);
  const apart = all.every(isApart);
  return (
    <div className="card table-card blockages">
      <table aria-label={label}>
        <thead>
          <tr>
            <th scope="col">{texts.identifier}</th>
            {!apart && <th scope="col">{t.journal.object}</th>}
            <th scope="col">{texts.service}</th>
            <th scope="col">{texts.by}</th>
            <th scope="col">{texts.since}</th>
            {!apart && <th scope="col">{texts.waiting}</th>}
          </tr>
        </thead>
        <tbody>
          {all.map((one) => {
            const look = one.object ? lookOf(one.object, modules) : null;
            const name = one.identifier ?? texts.noIdentifier;
            return (
              <tr key={one.id}>
                <th scope="row">
                  <div className="row blockage">
                    <span className="checkbox">
                      <input
                        type="checkbox"
                        aria-label={texts.select(name)}
                        checked={chosen.has(one.id)}
                        disabled={!canReplay(one) || (full && !chosen.has(one.id))}
                        onChange={(event) => choose(one.id, event.target.checked)}
                      />
                    </span>
                    {look && <IconTile icon={look.icon} color={look.color} />}
                    <span>
                      <Link className="event-identifier" to={path(`${BLOCKAGES}/${one.id}`)}>
                        {name}
                      </Link>{" "}
                      {one.personal && one.identifier && (
                        <span className="chip to-change">{t.webhooks.personal}</span>
                      )}
                    </span>
                  </div>
                </th>
                {!apart && (
                  <td data-label={t.journal.object}>
                    {one.object_names ? ownName(one.object_names) : one.object}
                  </td>
                )}
                <td data-label={texts.service}>{nameOf(one.service_id, one.sender)}</td>
                <td data-label={texts.by} className="cause">
                  <strong>{one.method ?? texts.unknownMethod}</strong>
                  <ul className="muted">
                    <IncomingProblem error={one.error} stuckOn={one.stuck_on} />
                  </ul>
                </td>
                <td data-label={texts.since}>
                  <time dateTime={one.received_at} title={moment(one.received_at)}>
                    {since(one.received_at)}
                  </time>
                </td>
                {!apart && (
                  <td data-label={texts.waiting}>
                    <span className={`chip ${one.waiting > 0 ? "prospect" : "inactive"}`}>
                      {texts.messages(one.waiting)}
                    </span>
                  </td>
                )}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

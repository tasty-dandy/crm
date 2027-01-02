import { useQuery } from "@tanstack/react-query";
import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { Found } from "../../api/types/Found.ts";
import type { OpenedRecord } from "../../api/types/OpenedRecord.ts";
import type { Spot } from "../../api/types/Spot.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { number } from "../../i18n/words.ts";
import { Button, Loading } from "../../ui/controls.tsx";
import { calendarDate } from "../../ui/format.ts";
import { Icon } from "../../ui/Icon.tsx";
import { usePhone } from "../../ui/Saving.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { useSettled } from "../../ui/useSettled.ts";
import type { ScreenModule } from "../module.ts";
import { useTenant } from "../tenant.ts";
import { type Item, ofRecord, ofScreen } from "./items.ts";
import { Marked } from "./Marked.tsx";
import { pagesAround, recordsOf, screensOf, SIZE } from "./pages.ts";
import { findScreens, type Screen } from "./places.ts";
import { Preview } from "./Preview.tsx";

/** Between two letters of someone who types. */
const TYPING = 150;

/** The filter of the screens. Those of the records are the names of their types. */
const SCREENS = "screens";

interface Props {
  screens: Screen[];
  modules: ScreenModule[];
  onClose: () => void;
  onOpen: (path: string) => void;
}

export function SearchWindow({ screens, modules, onClose, onOpen }: Props) {
  const { tenant, api } = useTenant();
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const list = useId();
  const phone = usePhone();
  const [typed, setTyped] = useState("");
  const [filter, setFilter] = useState<string | null>(null);
  const [page, setPage] = useState(0);
  const [at, setAt] = useState(0);

  const text = typed.trim();
  const wanted = useSettled(text, TYPING);
  const all = findScreens(screens, text);
  const some = all.first.length + all.last.length;
  const only = filter === SCREENS && some === 0 ? null : filter;
  const around = only === null || only === SCREENS ? all : { first: [], last: [] };
  const object = only === SCREENS ? null : only;
  const asked = only === SCREENS ? { skip: 0, take: 0 } : recordsOf(page, around.first.length);
  const search = useQuery({
    queryKey: [tenant.id, "search", "found", wanted, object, asked],
    queryFn: () => {
      const query = new URLSearchParams({ text: wanted, ...(object && { object }) });
      query.set("skip", String(asked.skip));
      query.set("take", String(asked.take));
      return api<Found>("GET", `/search?${query}`);
    },
    enabled: wanted !== "" && wanted === text,
    // The counts stay from one page to the next, never from one word to another.
    placeholderData: (before, query) => (query?.queryKey[3] === wanted ? before : undefined),
    gcTime: 0,
  });
  const recent = useQuery({
    queryKey: [tenant.id, "search", "opened"],
    queryFn: () => api<OpenedRecord[]>("GET", "/search/opened"),
    enabled: text === "",
    gcTime: 0,
  });

  const found = text !== "" && wanted === text ? search.data : undefined;
  const isNew = found !== undefined && !search.isPlaceholderData;
  // Nothing of this type any more: back to all of them.
  if (isNew && object && found.object !== object) {
    setFilter(null);
    setPage(0);
  }
  const records = only === SCREENS ? 0 : (found?.total ?? null);
  const { before, after } = screensOf(page, around, records);
  const items: Item[] =
    text === ""
      ? (recent.data ?? []).map((one) => ofRecord(one, modules))
      : [
          ...before.map(ofScreen),
          ...(isNew && only !== SCREENS ? found.results.map((one) => ofRecord(one, modules)) : []),
          ...after.map(ofScreen),
        ];
  const total = around.first.length + around.last.length + (records ?? 0);
  const pages = Math.ceil(total / SIZE);
  const chosen = items[Math.min(at, items.length - 1)];
  const isWaiting =
    text === "" ? recent.isPending : only !== SCREENS && !isNew && !search.isError;
  const query = text === "" ? recent : search;
  const error = (text === "" || wanted === text) && !query.data ? query.error : null;
  const isNone = text !== "" && !isWaiting && !error && total === 0;

  useEffect(() => {
    const opened = dialog.current!;
    opened.showModal();
    input.current!.focus();
    return () => opened.close();
  }, []);
  const option = chosen && `${list}-${items.indexOf(chosen)}`;
  useEffect(() => {
    if (option) document.getElementById(option)?.scrollIntoView({ block: "nearest" });
  }, [option]);

  function show(next: number) {
    if (next < 0 || next >= pages) return;
    setPage(next);
    setAt(0);
  }
  function choose(next: string | null) {
    setFilter(next);
    setPage(0);
    setAt(0);
    input.current?.focus();
  }
  const open = (item: Item | undefined) => item?.to && onOpen(item.to);
  function onKeyDown(event: KeyboardEvent) {
    if (event.nativeEvent.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    const last = items.length - 1;
    const keys: Record<string, () => void> = {
      ArrowDown: () => setAt(Math.min(at + 1, Math.max(last, 0))),
      ArrowUp: () => setAt(Math.max(Math.min(at, last) - 1, 0)),
      PageDown: () => show(page + 1),
      PageUp: () => show(page - 1),
      Enter: () => open(chosen),
    };
    const act = keys[event.key];
    if (!act) return;
    event.preventDefault();
    act();
  }

  const filters = [
    ...(found?.types ?? []).map(({ object: key, name, count }) => ({ key, name, count })),
    ...(some > 0 ? [{ key: SCREENS, name: t.search.screens, count: some }] : []),
  ].sort((one, other) => other.count - one.count);
  const sum = filters.reduce((before, { count }) => before + count, 0);

  return (
    // « Échap » does what a click beside it does.
    // oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions
    <dialog
      ref={dialog}
      className="global-search"
      aria-label={t.search.title}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      // Beside the window, which covers all of its own place.
      onClick={(event) => event.target === dialog.current && onClose()}
    >
      <div className="search-head">
        <Icon name="search" />
        <input
          ref={input}
          role="combobox"
          aria-label={t.search.placeholder}
          aria-expanded={items.length > 0}
          aria-controls={list}
          aria-autocomplete="list"
          aria-activedescendant={option}
          placeholder={t.search.placeholder}
          autoComplete="off"
          spellCheck={false}
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value);
            setPage(0);
            setAt(0);
          }}
          onKeyDown={onKeyDown}
        />
        <button type="button" className="search-close" aria-label={t.search.close} onClick={onClose}>
          <kbd aria-hidden="true">{t.search.escape}</kbd>
        </button>
      </div>
      {text !== "" && sum > 0 && (
        <fieldset className="search-filters" aria-label={t.search.filters}>
          <Filter name={t.search.all} count={sum} isOn={only === null} onClick={() => choose(null)} />
          {filters.map(({ key, name, count }) => (
            <Filter key={key} name={name} count={count} isOn={only === key} onClick={() => choose(key)} />
          ))}
        </fieldset>
      )}
      <div className="search-body">
        <div className="search-results">
          {text === "" && items.length > 0 && <h2 className="search-group">{t.search.recent}</h2>}
          {/* The list of a combobox: the tags for it only hold text. */}
          {/* oxlint-disable jsx-a11y/no-noninteractive-element-to-interactive-role, jsx-a11y/prefer-tag-over-role */}
          <ul id={list} role="listbox" aria-label={text === "" ? t.search.recent : t.search.results}>
            {items.map((item, index) => (
              // The keys of the input do the same.
              // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
              <li
                key={item.key}
                id={`${list}-${index}`}
                role="option"
                aria-selected={item === chosen}
                // Not when the list moves under it.
                onMouseMove={() => item !== chosen && setAt(index)}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => open(item)}
              >
                <Line item={item} typed={text} />
              </li>
            ))}
          </ul>
          {/* oxlint-enable jsx-a11y/no-noninteractive-element-to-interactive-role, jsx-a11y/prefer-tag-over-role */}
          {isWaiting && <Loading />}
          {error && (
            <div role="alert" className="search-said">
              <p>{messageOf(error)}</p>
              <Button busy={query.isFetching} onClick={() => void query.refetch()}>
                {t.common.retry}
              </Button>
            </div>
          )}
          {text === "" && recent.data?.length === 0 && <Said>{t.search.start}</Said>}
          {isNone && (
            <Said title={t.search.none(text)}>{found?.is_set ? t.search.noneHelp : null}</Said>
          )}
          {isNew && !found.is_set && (
            <Said title={t.search.unset}>{t.search.unsetHelp}</Said>
          )}
          {isNew && !found.complete && <Said>{t.search.partial}</Said>}
          {text !== "" && total > 0 && !isWaiting && (
            <Pages page={page} pages={pages} total={total} onShow={show} />
          )}
        </div>
        {!phone && chosen && (
          <Preview item={chosen} typed={text} onOpen={() => open(chosen)} />
        )}
      </div>
      <output className="visually-hidden">
        {text !== "" && !isWaiting && !error && t.search.count(total)}
      </output>
      {!phone && (
        <p className="search-keys" aria-hidden="true">
          <span>
            <kbd>↑</kbd> <kbd>↓</kbd> {t.search.keys.choose}
          </span>
          <span>
            <kbd>{t.search.keys.pageUp}</kbd> <kbd>{t.search.keys.pageDown}</kbd> {t.search.keys.turn}
          </span>
          <span>
            <kbd>{t.search.enter}</kbd> {t.search.keys.open}
          </span>
          <span>
            <kbd>{t.search.escape}</kbd> {t.search.keys.close}
          </span>
        </p>
      )}
    </dialog>
  );
}

function Said({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <div className="search-said">
      {title && <strong>{title}</strong>}
      {children && <p className="muted">{children}</p>}
    </div>
  );
}

function Filter({
  name,
  count,
  isOn,
  onClick,
}: {
  name: string;
  count: number;
  isOn: boolean;
  onClick: () => void;
}) {
  return (
    <button type="button" aria-pressed={isOn} onClick={onClick}>
      {name} <span>{number(count)}</span>
    </button>
  );
}

/** « E-mail : claire.morel@exemple.fr ». */
function spotText({ label, kind, text }: Spot): string {
  const value =
    kind === "date" ? calendarDate(text) : kind === "number" ? number(Number(text)) : text;
  return label ? label + t.common.colon + value : value;
}

function Line({ item, typed }: { item: Item; typed: string }) {
  const { name, type, icon, color, spots } = item;
  return (
    <>
      <IconTile icon={icon} color={color} />
      <span className="lines grow">
        <strong>
          <Marked text={name} typed={typed} />
        </strong>
        <span className="muted">
          {type}
          {spots.map((spot) => (
            <span key={`${spot.label} ${spot.text}`}>
              {" · "}
              <Marked text={spotText(spot)} typed={typed} />
            </span>
          ))}
        </span>
      </span>
    </>
  );
}

function Pages({
  page,
  pages,
  total,
  onShow,
}: {
  page: number;
  pages: number;
  total: number;
  onShow: (page: number) => void;
}) {
  const first = page * SIZE + 1;
  return (
    <div className="search-pages">
      <span className="muted">{t.search.range(first, Math.min(first + SIZE - 1, total), total)}</span>
      {pages > 1 && (
        <nav aria-label={t.search.pages}>
          <button
            type="button"
            aria-label={t.search.previous}
            disabled={page === 0}
            onClick={() => onShow(page - 1)}
          >
            <Icon name="left" />
          </button>
          {pagesAround(page, pages).map((one) => (
            <button
              key={one}
              type="button"
              aria-label={t.search.page(one + 1)}
              aria-current={one === page ? "page" : undefined}
              onClick={() => onShow(one)}
            >
              {number(one + 1)}
            </button>
          ))}
          <button
            type="button"
            aria-label={t.search.next}
            disabled={page >= pages - 1}
            onClick={() => onShow(page + 1)}
          >
            <Icon name="right" />
          </button>
        </nav>
      )}
    </div>
  );
}

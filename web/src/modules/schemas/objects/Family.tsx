import { type ReactNode, useId, useRef, useState } from "react";
import { Link, useLocation, useNavigate } from "react-router";
import { t } from "../../../i18n/index.ts";
import { openedFrom } from "../../../core/addresses.ts";
import { useHere, useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { number } from "../../../i18n/words.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { Hint } from "../../../ui/Hint.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import type { Arrival } from "./scope.ts";

interface Leading {
  label: string;
  /** Inside the tenant. */
  to: string;
  state?: Arrival;
  /** Whether it is on the screen. Without it, the address tells. */
  current?: boolean;
}

export interface FamilyItem extends Omit<Leading, "to"> {
  key: string;
  /** Without it, there is nothing to open. */
  to?: string;
  /** Part of the one above. */
  under?: boolean;
  /** In small, beside its name. */
  detail?: string | undefined;
  /** Someone has something to do there: what. */
  waits?: string;
  /** Whether this person can have it deleted: its page asks, as its own button does. */
  deletable?: boolean;
}

interface Props {
  /** What this browser remembers it by. */
  id: string;
  title: string;
  /** Nothing while they are read. */
  items: FamilyItem[] | undefined;
  /** What it is for, told when the pointer stays still on its name. */
  intro: string;
  /** Open until someone closes it, where there is room. */
  usual?: boolean;
  error?: unknown;
  /** Makes another one. */
  add?: Leading | false;
  /** The page about all of them: `always`, even when there is none here. */
  all?: Leading & { always?: boolean };
  /** After its items: whether that is on the screen. */
  active?: boolean;
  children?: ReactNode;
}

/** In « Modules »: what is of a same kind, on one line that opens. */
export function Family({
  id,
  title,
  items,
  intro,
  usual = false,
  error,
  add,
  all,
  active = false,
  children,
}: Props) {
  const { path } = useTenant();
  const { pathname } = useLocation();
  const here = useHere();
  const origin = useOrigin();
  const list = useId();
  const line = useRef<HTMLButtonElement>(null);
  const hint = useId();
  const navigate = useNavigate();
  const stored = `crm.modules.${id}`;
  const [chosen, setChosen] = useState(() => localStorage.getItem(stored));
  /** What was on the screen when it was closed. */
  const [closedOn, setClosedOn] = useState<string>();

  const isShown = ({ to, current }: Pick<Leading, "current"> & { to?: string }, exact = false) => {
    if (current !== undefined || to === undefined) return current ?? false;
    const [there] = path(to).split("?");
    return pathname === there || (!exact && pathname.startsWith(`${there}/`));
  };
  const adds = add ? isShown(add) : false;
  const whole = all ? isShown(all, true) : false;
  const shown =
    items?.find((item) => isShown(item))?.key ??
    (adds ? "+" : whole ? "*" : active ? "active" : undefined);
  const roomy = !matchMedia("(max-width: 800px)").matches;
  // What is on the screen is never hidden, unless someone closes it there.
  const open =
    shown !== undefined
      ? closedOn !== shown
      : chosen === null
        ? usual && roomy
        : chosen === "open";
  const toggle = () => {
    const choice = open ? "closed" : "open";
    localStorage.setItem(stored, choice);
    setChosen(choice);
    setClosedOn(open ? shown : undefined);
  };
  const count = items?.filter(({ under }) => !under).length ?? 0;
  const marked = (current: boolean) => (current ? "true" : undefined);

  return (
    <nav aria-label={title} className="family">
      <div className="family-head">
        <h3>
          <button
            ref={line}
            type="button"
            aria-expanded={open}
            aria-controls={list}
            aria-describedby={intro ? hint : undefined}
            onClick={toggle}
          >
            <Icon name={open ? "down" : "right"} size={16} />
            <span className="grow">{title}</span>
            {count > 0 && (
              <span className="family-count">{number(count)}</span>
            )}
          </button>
        </h3>
        {add && (
          <Link
            className="family-add"
            // Already there: it still leads back to the page before.
            to={path(openedFrom(add.to, adds ? origin : here))}
            state={add.state}
            aria-label={add.label}
            title={add.label}
            aria-current={marked(adds)}
          >
            <Icon name="plus" size={16} />
          </Link>
        )}
      </div>
      {intro && <Hint id={hint} text={intro} about={line} />}
      <div id={list} hidden={!open} className="family-items">
        <ErrorNote error={error} />
        {items?.length === 0 && (
          <>
            <p className="muted family-none">{t.objects.noneYet}</p>
            {/* With a finger, nothing stays still above its name. */}
            <p className="muted family-intro">{intro}</p>
          </>
        )}
        <ul>
          {items?.map((item) => {
            const { key, label, detail, waits, to, state, deletable } = item;
            const askedToDelete: Arrival = { ...state, deleting: true };
            const told = (
              <>
                {label}
                {detail && (
                  <>
                    {" "}
                    <small>{detail}</small>
                  </>
                )}
                {waits && (
                  <>
                    {" "}
                    <span className="family-waits" title={waits}>
                      <span className="visually-hidden">{waits}</span>
                    </span>
                  </>
                )}
              </>
            );
            return (
              <li key={key} {...(item.under && { className: "under" })}>
                {to === undefined ? (
                  <span>{told}</span>
                ) : (
                  <Link to={path(to)} state={state} aria-current={marked(key === shown)}>
                    {told}
                  </Link>
                )}
                {to !== undefined && deletable && (
                  <button
                    type="button"
                    className="family-delete"
                    aria-label={t.common.deleteNamed(label)}
                    title={t.common.deleteNamed(label)}
                    onClick={() => void navigate(path(to), { state: askedToDelete })}
                  >
                    <Icon name="trash" size={16} />
                  </button>
                )}
              </li>
            );
          })}
          {all && items && (items.length > 0 || all.always) && (
            <li key="*">
              <Link to={path(all.to)} aria-current={marked(whole)}>
                {all.label}
              </Link>
            </li>
          )}
        </ul>
        {children}
      </div>
    </nav>
  );
}

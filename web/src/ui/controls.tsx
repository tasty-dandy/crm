import { useIsMutating, useQueryClient } from "@tanstack/react-query";
import {
  type ButtonHTMLAttributes,
  createContext,
  type InputHTMLAttributes,
  type ReactNode,
  type RefObject,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Link, type Location, type NavigateOptions, useBlocker, useLocation, useNavigate } from "react-router";
import { t } from "../i18n/index.ts";
import { type ApiError, isRefused } from "../api/error.ts";
import { messageOf } from "../i18n/messages.ts";
import { Icon } from "./Icon.tsx";
import { keyOf, refusedBy, Refused } from "./Refused.tsx";
import { Saving, SAVES } from "./Saving.tsx";

/** Id of the text explaining why some buttons are greyed. */
export const LOCK_NOTE = "droits";

/** Id of the text telling that nothing can be added or changed for now. */
export const ENTRY_NOTE = "saisie";

/** Whether nothing can be added or changed for now, whatever the rights. */
export const EntryBlocked = createContext(false);

interface Look {
  primary?: boolean;
  /** Takes something away for good. */
  danger?: boolean;
  /** Shown, but the person may not use it. The page explains why. */
  locked?: boolean;
}

interface Purpose {
  /**
   * Adds or changes something in the tenant, or leads there: greyed when
   * entries are blocked. Always so for a button that submits a form.
   */
  writes?: boolean;
}

/** Id of the text that explains why it is greyed. */
function useLock(locked: boolean | undefined, writes: boolean | undefined) {
  const blocked = useContext(EntryBlocked);
  return locked ? LOCK_NOTE : blocked && writes ? ENTRY_NOTE : undefined;
}

function look({ primary, danger, locked }: Look) {
  if (locked) return "button locked";
  return `button ${primary ? "primary" : "secondary"}${danger ? " danger" : ""}`;
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> &
  Look &
  Purpose & {
    busy?: boolean;
    /** Has nothing to do for now. Keeps the focus, unlike `disabled`. */
    idle?: boolean;
  };

export function Button({
  primary,
  danger,
  locked,
  writes,
  busy,
  idle,
  onClick,
  className,
  ...rest
}: ButtonProps) {
  const lock = useLock(locked, writes || rest.type === "submit");
  const inactive = lock || busy || idle;
  return (
    <button
      type="button"
      {...rest}
      className={`${look({ primary, danger, locked: Boolean(lock) || idle })} ${className ?? ""}`}
      aria-disabled={inactive ? true : undefined}
      aria-busy={busy || undefined}
      aria-describedby={lock ?? rest["aria-describedby"]}
      onClick={(event) => {
        if (inactive) event.preventDefault();
        else onClick?.(event);
      }}
    />
  );
}

/**
 * Saves what stays open afterwards. Without anything to save, it says so: whoever
 * clicked sees at once that it is done.
 */
export function SaveButton({
  changed,
  busy,
  locked = false,
  idle = false,
  onClick,
}: {
  /** Something is not saved yet. */
  changed: boolean;
  busy: boolean;
  locked?: boolean;
  /** Cannot be saved as it is. */
  idle?: boolean;
  /** Out of a form. */
  onClick?: () => void;
}) {
  const saved = !changed && !busy && !locked;
  return (
    <SavingButton
      busy={busy}
      locked={locked}
      idle={!changed || idle}
      onClick={onClick}
      className={saved ? "saved" : undefined}
    >
      {saved && <Icon name="check" size={18} />}
      {saved ? t.common.isSaved : t.common.save}
    </SavingButton>
  );
}

/** The same when saving leaves the page: there is always something to do. */
export function SavingButton({
  busy,
  locked = false,
  idle = false,
  onClick,
  className,
  children,
}: {
  busy: boolean;
  locked?: boolean;
  idle?: boolean;
  /** Out of a form. */
  onClick?: (() => void) | undefined;
  className?: string | undefined;
  children: ReactNode;
}) {
  const submits = !locked && !onClick;
  return (
    <Saving submits={submits} inactive={busy || idle}>
      {(submit) => (
        <Button
          type={submits && !submit ? "submit" : "button"}
          primary
          writes
          locked={locked}
          busy={busy}
          idle={idle}
          onClick={submit ?? onClick}
          className={className}
          {...SAVES}
        >
          {children}
        </Button>
      )}
    </Saving>
  );
}

export function LinkButton({
  to,
  children,
  "aria-label": label,
  writes,
  ...props
}: Look & Purpose & { to: string; children: ReactNode; "aria-label"?: string }) {
  if (useLock(props.locked, writes)) {
    return (
      <Button locked={props.locked} writes={writes} aria-label={label}>
        {children}
      </Button>
    );
  }
  return (
    <Link className={look(props)} to={to} aria-label={label}>
      {children}
    </Link>
  );
}

type Opened = { to: string; onOpen?: never } | { to?: never; onOpen: () => void };

/**
 * What a line of a list opens: a page (`to`), or a window (`onOpen`). Goes on
 * the name of the line. The whole line, of class `opens`, then answers to a
 * click, besides its own buttons and links.
 */
export function Opener({
  to,
  onOpen,
  locked,
  writes,
  children,
  "aria-label": label,
}: Opened & Pick<Look, "locked"> & Purpose & { children: ReactNode; "aria-label"?: string }) {
  const lock = useLock(locked, writes);
  if (to !== undefined && !lock) {
    return (
      <Link className="opener" to={to} aria-label={label}>
        {children}
      </Link>
    );
  }
  return (
    <button
      type="button"
      className="opener"
      aria-label={label}
      aria-haspopup={onOpen && "dialog"}
      aria-disabled={lock ? true : undefined}
      aria-describedby={lock}
      onClick={lock ? undefined : onOpen}
    >
      {children}
    </button>
  );
}

export function LockNote({ title, children }: { title: string; children: ReactNode }) {
  return (
    <p id={LOCK_NOTE} className="banner warm">
      <Icon name="lock" size={20} />
      <span>
        <strong>{title}</strong> {children}
      </span>
    </p>
  );
}

interface LabeledProps {
  label: string;
  optional?: boolean;
  help?: string;
  /** What to know about the value, which can stay as it is. */
  warning?: string | undefined;
  error?: string | null;
  children: (attributes: {
    id: string;
    "aria-describedby": string | undefined;
    "aria-invalid": true | undefined;
  }) => ReactNode;
}

/** A label, its control, and the help or error that goes with them. */
export function Labeled({ label, optional, help, warning, error, children }: LabeledProps) {
  const id = useId();
  const note = error ?? warning ?? help;
  return (
    <div className="field">
      <label htmlFor={id}>
        {label}
        {optional && <span className="optional"> {t.common.optional}</span>}
      </label>
      {children({
        id,
        "aria-describedby": note ? `${id}-note` : undefined,
        "aria-invalid": error ? true : undefined,
      })}
      {note && (
        <span id={`${id}-note`} className={error ? "error" : warning ? "warning" : "help"}>
          {note}
        </span>
      )}
    </div>
  );
}

type InputProps = Omit<LabeledProps, "children"> &
  Omit<InputHTMLAttributes<HTMLInputElement>, "onChange" | "value"> & {
    value: string;
    onChange: (value: string) => void;
  };

export function TextInput({ label, optional, help, error, value, onChange, ...rest }: InputProps) {
  return (
    <Labeled label={label} optional={optional} help={help} error={error}>
      {(attributes) => (
        <input
          {...rest}
          {...attributes}
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      )}
    </Labeled>
  );
}

export function PasswordInput({ label, help, error, value, onChange, ...rest }: InputProps) {
  const [visible, setVisible] = useState(false);
  return (
    <Labeled label={label} help={help} error={error}>
      {(attributes) => (
        <span className="with-action">
          <input
            {...rest}
            {...attributes}
            type={visible ? "text" : "password"}
            value={value}
            onChange={(event) => onChange(event.target.value)}
          />
          <button
            type="button"
            className="reveal"
            aria-label={visible ? t.common.hideTyping : t.common.showTyping}
            title={visible ? t.common.hide : t.common.show}
            onClick={() => setVisible(!visible)}
          >
            <Icon name={visible ? "eyeOff" : "eye"} size={20} />
          </button>
        </span>
      )}
    </Labeled>
  );
}

interface SelectProps extends Omit<LabeledProps, "children"> {
  value: string;
  onChange: (value: string) => void;
  /** Those with the same `group`, one after the other, are under its name. */
  options: SelectOption[];
  disabled?: boolean;
}

interface SelectOption {
  value: string;
  label: string;
  group?: string;
  disabled?: boolean;
  /** The present one, that is not offered any more. */
  withdrawn?: true;
}

const toOption = ({ value, label, disabled, withdrawn }: SelectOption) => (
  <option key={value} value={value} hidden={withdrawn} disabled={disabled || withdrawn}>
    {label}
  </option>
);

function grouped(options: SelectOption[]) {
  const groups: { group: string | undefined; options: SelectOption[] }[] = [];
  for (const option of options) {
    const last = groups.at(-1);
    if (last && last.group === option.group) last.options.push(option);
    else groups.push({ group: option.group, options: [option] });
  }
  return groups;
}

export function Select({ value, onChange, options, disabled, ...labeled }: SelectProps) {
  const withdrawn = options.some((option) => option.withdrawn && option.value === value);
  return (
    <Labeled {...labeled} warning={withdrawn ? t.records.notOffered : undefined}>
      {(attributes) => (
        <select
          {...attributes}
          className={withdrawn ? "to-change" : undefined}
          disabled={disabled}
          value={value}
          onChange={(event) => onChange(event.target.value)}
        >
          {grouped(options).map(({ group, options: those }) =>
            group ? (
              <optgroup key={group} label={group}>
                {those.map(toOption)}
              </optgroup>
            ) : (
              those.map(toOption)
            ),
          )}
        </select>
      )}
    </Labeled>
  );
}

export function Checkbox({
  label,
  checked,
  onChange,
  disabled,
  help,
}: {
  label: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  help?: string | undefined;
}) {
  const id = useId();
  const box = (
    <label className="checkbox">
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        aria-describedby={help && id}
        onChange={(event) => onChange(event.target.checked)}
      />
      {label}
    </label>
  );
  if (!help) return box;
  return (
    <div>
      {box}
      <p id={id} className="checkbox-help muted">
        {help}
      </p>
    </div>
  );
}

/** One choice among a few, all in sight. */
export function Radios<T extends string>({
  label,
  value,
  onChange,
  options,
  error,
}: {
  label: string;
  value: T | null;
  onChange: (value: T) => void;
  /** With a `help`, each one is in a frame of its own. */
  options: {
    value: T;
    label: ReactNode;
    help?: string | undefined;
    /** At the end of its frame. */
    aside?: ReactNode;
    disabled?: boolean;
  }[];
  error?: string | null;
}) {
  const name = useId();
  const framed = options.some(({ help }) => help);
  return (
    <fieldset className="stack tight" aria-describedby={error ? `${name}-error` : undefined}>
      <legend>{label}</legend>
      {options.map((option) => (
        <label key={option.value} className={framed ? "checkbox framed" : "checkbox"}>
          <input
            type="radio"
            name={name}
            checked={option.value === value}
            disabled={option.disabled}
            onChange={() => onChange(option.value)}
          />
          {framed ? (
            <>
              <span className="lines grow">
                <strong>{option.label}</strong>
                {option.help && <span className="muted">{option.help}</span>}
              </span>
              {option.aside}
            </>
          ) : (
            option.label
          )}
        </label>
      ))}
      {error && (
        <span id={`${name}-error`} className="error">
          {error}
        </span>
      )}
    </fieldset>
  );
}

/** Opens as soon as it is rendered; the parent removes it on close. */
export function Dialog({
  title,
  actions,
  onClose,
  children,
}: {
  title: string;
  /** Beside the title. */
  actions?: ReactNode;
  onClose: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      {actions ? (
        <div className="row apart">
          <h2 id={id}>{title}</h2>
          {actions}
        </div>
      ) : (
        <h2 id={id}>{title}</h2>
      )}
      {children}
    </dialog>
  );
}

export function ErrorNote({ error }: { error: unknown }) {
  // They were asked, and chose not to go on.
  const asked = ["views_read", "similar_records", "records_to_settle"] as const;
  if (!error || asked.some((reason) => isRefused(error, reason))) return null;
  const rules = refusedBy(error);
  // Another refusal starts again: nothing of the previous one is kept.
  if (rules) return <Refused key={keyOf(error)} error={error as ApiError} {...rules} />;
  return (
    <p role="alert" className="banner alert">
      {messageOf(error)}
    </p>
  );
}

/** Replaces a part of a page that could not be loaded. */
export function LoadFailure({ error, retry }: { error: unknown; retry: () => void }) {
  return (
    <div role="alert" className="card centered">
      <h2>{t.common.notShown}</h2>
      <p className="muted">{messageOf(error)}</p>
      <Button onClick={retry}>{t.common.retry}</Button>
    </div>
  );
}

/** Only shows up if it lasts. */
export function Loading() {
  return <output className="loading">{t.common.loading}</output>;
}

/** Instead of the usual ones. */
interface LeavingTexts {
  loses?: string;
  stay?: string;
  leave?: string;
}

/** What the page is saved with. `null` when it cannot be from there. */
type ToSave = RefObject<HTMLFormElement | null> | (() => void) | null;

/**
 * Asks before leaving a page whose changes would be lost, or saves them first.
 * The page shows what `dialog` holds, and calls `release` once they are saved.
 * It then goes elsewhere with `leave`: someone who chose where to go meanwhile
 * gets there. What stays open once saved needs neither, as nothing is changed
 * any more, or `kept` if it takes longer to show it.
 */
/** The step of what is made in several ones, in the state of the address. */
const stepOf = ({ state }: Location) =>
  JSON.stringify((state as { step?: unknown } | null)?.step ?? null);

/** What is typed and not saved yet, on the whole page. */
const typed = new Set<object>();
const listeners = new Set<() => void>();
const listen = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** For what is outside of the page, and would take away what is being typed there. */
export const useAnyUnsaved = () => useSyncExternalStore(listen, () => typed.size > 0);

/**
 * Once the browser is back on the first step of what was made. Listened to from the start: the
 * listeners of the window are called in their order, and the router would show that step.
 */
let backOnFirst: (() => void) | null = null;
if (typeof window !== "undefined") {
  window.addEventListener("popstate", () => {
    backOnFirst?.();
    backOnFirst = null;
  });
}

export function useUnsavedChanges(changed: boolean, toSave: ToSave, texts: LeavingTexts = {}) {
  const released = useRef(false);
  const leaving = useRef(false);
  /** Saved, and another address is already loading. */
  const unloading = useRef(false);
  /** Until the steps of what was made are left behind. */
  const steppingBack = useRef<Promise<void> | null>(null);
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const queryClient = useQueryClient();
  const running = useIsMutating();
  const blocker = useBlocker(({ currentLocation, nextLocation, historyAction }) => {
    // The page stays where it is.
    if (steppingBack.current && historyAction === "POP") return false;
    const samePage = currentLocation.pathname === nextLocation.pathname;
    if (samePage && stepOf(currentLocation) === stepOf(nextLocation)) return false;
    if (changed && !released.current) return true;
    leaving.current = true;
    return false;
  });
  /** Where to go once it is saved. Going elsewhere meanwhile asks again. */
  const [next, setNext] = useState<Location | null>(null);
  const asked = useRef<(() => void) | null>(null);
  const saving = blocker.state === "blocked" && blocker.location === next;
  useEffect(() => {
    if (!changed) return;
    const warn = (event: BeforeUnloadEvent) => {
      if (!released.current) event.preventDefault();
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [changed]);
  useEffect(() => {
    const note = () => {
      unloading.current = released.current;
    };
    window.addEventListener("beforeunload", note);
    return () => window.removeEventListener("beforeunload", note);
  }, []);
  useEffect(() => {
    if (!changed) return;
    const one = {};
    const tell = () => listeners.forEach((listener) => listener());
    typed.add(one);
    tell();
    return () => {
      typed.delete(one);
      tell();
    };
  }, [changed]);
  const proceed = () => {
    if (blocker.state !== "blocked") return;
    leaving.current = true;
    blocker.proceed();
  };
  useEffect(() => {
    if (!saving) return;
    if (!changed) {
      leaving.current = true;
      blocker.proceed();
      return;
    }
    // Not before the dialog is closed: nothing else can be reached until then.
    asked.current?.();
    asked.current = null;
    // Refused, or something is to be answered first: the page tells what.
    if (queryClient.isMutating() === 0) blocker.reset();
  }, [saving, changed, running, blocker, queryClient]);
  const saveAndLeave = () => {
    if (blocker.state !== "blocked") return;
    asked.current = () => {
      if (typeof toSave === "function") toSave();
      else toSave?.current?.requestSubmit();
    };
    setNext(blocker.location);
  };
  // Another step of the same thing: it cannot be saved, then go on being made.
  const saves =
    toSave && blocker.state === "blocked" && blocker.location.pathname !== pathname;
  const dialog = blocker.state === "blocked" && !saving && (
    <Dialog title={t.common.leaving} onClose={blocker.reset}>
      <p>{texts.loses ?? t.common.leavingLoses}</p>
      <div className="row">
        {saves && (
          <Button primary writes onClick={saveAndLeave}>
            {t.common.saveAndLeave}
          </Button>
        )}
        <Button primary={!saves} onClick={blocker.reset}>
          {texts.stay ?? t.common.keepTyping}
        </Button>
        <Button onClick={proceed}>{texts.leave ?? t.common.leave}</Button>
      </div>
    </Dialog>
  );
  return {
    dialog,
    /**
     * `steps`: how many of them are left behind, for what is made in several ones. Going back
     * never leads to them again. It is done at once, before anything shows what was made:
     * afterwards, it would cancel the address that someone opens then.
     */
    release: (steps = 0) => {
      released.current = true;
      // Asked to leave before the answer came: nothing is lost any more.
      proceed();
      if (steps === 0 || leaving.current || unloading.current) return;
      const here = window.location.pathname + window.location.search;
      const { key, usr } = window.history.state as { key?: string; usr?: unknown };
      steppingBack.current = new Promise((done) => {
        // The page stays as it is, in the place of that step.
        backOnFirst = () => {
          window.history.replaceState({ ...window.history.state, key, usr }, "", here);
          // Once the router knows it too.
          setTimeout(() => {
            steppingBack.current = null;
            done();
          });
        };
        void navigate(-steps);
      });
    },
    kept: () => {
      if (saving) proceed();
    },
    leave: (to: string, options: NavigateOptions = {}) => {
      const go = () => {
        if (!leaving.current) void navigate(to, options);
      };
      if (steppingBack.current) void steppingBack.current.then(go);
      else go();
    },
  };
}

export function BackLink({ to, children }: { to: string; children: ReactNode }) {
  return (
    <Link className="back" to={to}>
      <Icon name="left" />
      {children}
    </Link>
  );
}

/** `null`: what is around has one. */
export function usePageTitle(title: string | null) {
  useEffect(() => {
    if (title !== null) document.title = `${title} · CRM`;
  }, [title]);
}

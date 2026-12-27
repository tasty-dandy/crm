import {
  type ButtonHTMLAttributes,
  type InputHTMLAttributes,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Link, useBlocker } from "react-router";
import { ApiError } from "../api/client.ts";
import { Icon } from "./Icon.tsx";

/** Id of the text explaining why some buttons are greyed. */
export const LOCK_NOTE = "droits";

interface Look {
  primary?: boolean;
  /** Shown, but the person may not use it. The page explains why. */
  locked?: boolean;
}

function look({ primary, locked }: Look) {
  return `button ${locked ? "locked" : primary ? "primary" : "secondary"}`;
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> &
  Look & {
    busy?: boolean;
    /** Has nothing to do for now. Keeps the focus, unlike `disabled`. */
    idle?: boolean;
  };

export function Button({ primary, locked, busy, idle, onClick, className, ...rest }: ButtonProps) {
  const inactive = locked || busy || idle;
  return (
    <button
      type="button"
      {...rest}
      className={`${look({ primary, locked: locked || idle })} ${className ?? ""}`}
      aria-disabled={inactive || undefined}
      aria-busy={busy || undefined}
      aria-describedby={locked ? LOCK_NOTE : undefined}
      onClick={(event) => {
        if (inactive) event.preventDefault();
        else onClick?.(event);
      }}
    />
  );
}

export function LinkButton({ to, children, ...props }: Look & { to: string; children: ReactNode }) {
  if (props.locked) return <Button locked>{children}</Button>;
  return (
    <Link className={look(props)} to={to}>
      {children}
    </Link>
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
  error?: string | null;
  children: (attributes: {
    id: string;
    "aria-describedby": string | undefined;
    "aria-invalid": true | undefined;
  }) => ReactNode;
}

/** A label, its control, and the help or error that goes with them. */
export function Labeled({ label, optional, help, error, children }: LabeledProps) {
  const id = useId();
  const note = error ?? help;
  return (
    <div className="field">
      <label htmlFor={id}>
        {label}
        {optional && <span className="optional"> (facultatif)</span>}
      </label>
      {children({
        id,
        "aria-describedby": note ? `${id}-note` : undefined,
        "aria-invalid": error ? true : undefined,
      })}
      {note && (
        <span id={`${id}-note`} className={error ? "error" : "help"}>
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
            aria-label={visible ? "Masquer la saisie" : "Afficher la saisie"}
            title={visible ? "Masquer" : "Afficher"}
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
  options: { value: string; label: string }[];
}

export function Select({ value, onChange, options, ...labeled }: SelectProps) {
  return (
    <Labeled {...labeled}>
      {(attributes) => (
        <select {...attributes} value={value} onChange={(event) => onChange(event.target.value)}>
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      )}
    </Labeled>
  );
}

export function Checkbox({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="checkbox">
      <input
        type="checkbox"
        checked={checked}
        onChange={(event) => onChange(event.target.checked)}
      />
      {label}
    </label>
  );
}

/** Opens as soon as it is rendered; the parent removes it on close. */
export function Dialog({
  title,
  onClose,
  children,
}: {
  title: string;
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
      <h2 id={id}>{title}</h2>
      {children}
    </dialog>
  );
}

export function ErrorNote({ error }: { error: unknown }) {
  if (!error) return null;
  return (
    <p role="alert" className="banner alert">
      {messageOf(error)}
    </p>
  );
}

/** What is wrong with a value, to show next to it. */
export function problemOf(error: unknown, field: string): string | null {
  return error instanceof ApiError && error.field === field ? error.message : null;
}

export function messageOf(error: unknown): string {
  return error instanceof ApiError ? error.message : "Un problème inattendu est survenu.";
}

/** Replaces a part of a page that could not be loaded. */
export function LoadFailure({ error, retry }: { error: unknown; retry: () => void }) {
  return (
    <div role="alert" className="card centered">
      <h2>Impossible d'afficher cette page</h2>
      <p className="muted">{messageOf(error)}</p>
      <Button onClick={retry}>Réessayer</Button>
    </div>
  );
}

/** Only shows up if it lasts. */
export function Loading() {
  return (
    <output className="loading">Chargement…</output>
  );
}

/**
 * Asks before leaving a page whose changes would be lost. The page shows what
 * `dialog` holds, and calls `release` once they are saved.
 */
export function useUnsavedChanges(changed: boolean) {
  const released = useRef(false);
  const blocker = useBlocker(
    ({ currentLocation, nextLocation }) =>
      changed && !released.current && currentLocation.pathname !== nextLocation.pathname,
  );
  useEffect(() => {
    if (!changed) return;
    const warn = (event: BeforeUnloadEvent) => {
      if (!released.current) event.preventDefault();
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [changed]);
  const dialog = blocker.state === "blocked" && (
    <Dialog title="Quitter sans enregistrer ?" onClose={blocker.reset}>
      <p>Vos changements seront perdus.</p>
      <div className="row">
        <Button primary onClick={blocker.reset}>
          Continuer la saisie
        </Button>
        <Button onClick={blocker.proceed}>Quitter sans enregistrer</Button>
      </div>
    </Dialog>
  );
  return {
    dialog,
    release: () => {
      released.current = true;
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

export function usePageTitle(title: string) {
  useEffect(() => {
    document.title = `${title} · CRM`;
  }, [title]);
}

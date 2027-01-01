import { type ReactNode, useEffect, useEffectEvent, useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Action } from "../../../api/types/Action.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import { languagesOf } from "../../../core/languages.ts";
import { SettingsLockText } from "../../../core/SettingsLock.tsx";
import { useTenant } from "../../../core/tenant.ts";
import { Uses } from "../../../core/Uses.tsx";
import { culture, languageOf, t } from "../../../i18n/index.ts";
import { problemOf } from "../../../i18n/messages.ts";
import { capital, languageName, type Reason } from "../../../i18n/words.ts";
import {
  type Property,
  PropertyGrid,
  type PropertyGridProps,
  type Value,
} from "../../../property-grid/index.ts";
import { missingIn } from "./missing.ts";
import { Button, Dialog, ErrorNote, LOCK_NOTE } from "../../../ui/controls.tsx";
import { useReveal } from "../../../ui/Saving.tsx";
import { englishName, otherLanguages, proposable } from "./naming.ts";
import { isOwn } from "./ownLists.ts";
import { useProposedName } from "./proposals.ts";

type Props = Omit<PropertyGridProps, "texts" | "locale" | "notice" | "startsAt"> & {
  /** Something new: the cursor is in the first thing to type, and all that is missing is told. */
  making?: boolean;
  /** Why nothing can be changed. */
  lock?: ReactNode;
  /** What it is now, whatever can be done with it. */
  about?: string;
  /** What to know about the subject. */
  warning?: ReactNode;
  /** What was just done. */
  done?: string | null | undefined;
};

/** The property grid, with the words of the CRM. */
export function Grid({ making, lock, warning, done, onSubmit, errors, ...props }: Props) {
  /** The subject that someone tried to save with something missing. */
  const [asked, setAsked] = useState<string>();
  /** The names that were proposed, by key. */
  const [proposed, setProposed] = useState<Record<string, boolean>>({});
  const { tenant } = useTenant();
  const { subject, values, onChange } = props;
  useReveal(Object.keys(errors ?? {}).length > 0);
  const names = onChange ? proposable(tenant, props.properties, making === true) : [];
  const properties = props.properties.map((one) =>
    proposed[one.key] && names.some(({ other }) => other === one.key)
      ? { ...one, help: t.objects.proposed }
      : one,
  );
  const first =
    making && props.properties.find((one) => one.type === "text" && !one.readOnly);
  const missing = making ? missingIn(props.properties, props.values) : [];
  const told =
    asked === props.subject
      ? Object.fromEntries(missing.map((key) => [key, t.reasons.required]))
      : undefined;
  const notices = [
    done && <span key="done">{done}</span>,
    warning && <span key="warning">{warning}</span>,
    lock && (
      <span key="lock" id={LOCK_NOTE}>
        {lock}
      </span>
    ),
  ].filter(Boolean);
  const grid = (
    <PropertyGrid
      {...props}
      properties={properties}
      {...(first && { startsAt: first.key })}
      errors={{ ...errors, ...told }}
      {...(onSubmit && {
        // All that is missing is told at once: the server tells the first one only.
        onSubmit: (by) => {
          setAsked(missing.length > 0 ? props.subject : undefined);
          if (missing.length === 0) onSubmit(by);
        },
      })}
      {...(notices.length > 0 && {
        notice: {
          tone: lock || warning ? "warning" : "success",
          text: <span className="notices">{notices}</span>,
        },
      })}
      texts={{ yes: t.common.yes, no: t.common.no, choose: t.objects.choose }}
      locale={culture}
    />
  );
  return (
    <>
      {names.map(({ from, to, name, other }) => (
        <Proposal
          key={`${subject} ${other}`}
          from={from}
          to={to}
          name={String(values[name] ?? "")}
          other={String(values[other] ?? "")}
          onPropose={(name) => onChange?.(other, name)}
          onProposed={(is) => setProposed((before) => ({ ...before, [other]: is }))}
        />
      ))}
      {grid}
    </>
  );
}

/** Fills in a name in a language while the other one is typed. Shows nothing itself. */
function Proposal({
  onPropose,
  onProposed,
  ...names
}: {
  from: Language;
  to: Language;
  name: string;
  other: string;
  onPropose: (name: string) => void;
  /** Whether the one there was proposed, each time that it changes. */
  onProposed: (is: boolean) => void;
}) {
  const is = useProposedName(names, true, onPropose);
  const tell = useEffectEvent(onProposed);
  useEffect(() => tell(is), [is]);
  return null;
}

/** Why the fields cannot be changed, if they cannot. */
export function useFieldLock(): ReactNode {
  const { tenant, can } = useTenant();
  if (!can("schemas.write")) {
    return <ReadOnly>{t.common.askAccess(t.schemas.toEdit, tenant.name)}</ReadOnly>;
  }
  return tenant.settings_locked && <SettingsLockText />;
}

/**
 * The same for the lists. Only administrators change those of the CRM, and whoever changes the
 * fields changes those that come with them.
 */
export function useListLock(table: StructureTable): ReactNode {
  const locks = useListLocks();
  return isOwn(table) ? locks.own : locks.native;
}

/** `own`: for the lists that the tenant made. `native`: for those of the CRM. */
export const useListLocks = () => ({ own: useFieldLock(), native: useNativeListLock() });

function useNativeListLock(): ReactNode {
  const { tenant } = useTenant();
  if (!tenant.is_admin) return <ReadOnly>{t.core.settingsLocked(tenant.name)}</ReadOnly>;
  return tenant.settings_locked && <SettingsLockText />;
}

function ReadOnly({ children }: { children: string }) {
  return (
    <>
      <strong>{t.common.readOnly}</strong> {children}
    </>
  );
}

/** Of the names, in the words of the server. */
export const LABELS = "labels.";

/** A name in each language: the one of the tenant first, then its translations. */
export function nameProperties(tenant: TenantAccess, readOnly: boolean, help?: string): Property[] {
  const [own, ...others] = languagesOf(tenant);
  return [nameProperty(own, readOnly, help), ...translated(own, others, readOnly)];
}

/** The same for something new: the name in English is asked with the first one. */
export function newNameProperties(
  tenant: TenantAccess,
  readOnly: boolean,
  help?: string,
): Property[] {
  const [own] = languagesOf(tenant);
  const name = nameProperty(own, readOnly, help);
  // Told to whoever reads the screens in another language: the key comes from it.
  const inEnglish = own === "en" && languageOf(culture) !== "en";
  return [
    inEnglish ? { ...name, label: t.objects.englishName, help: t.objects.englishHelp } : name,
    ...englishName(tenant, readOnly, LABELS),
    ...translated(own, otherLanguages(tenant), readOnly),
  ];
}

const nameProperty = (own: Language, readOnly: boolean, help?: string): Property => ({
  key: LABELS + own,
  label: t.common.name,
  group: "general",
  type: "text",
  required: true,
  readOnly,
  ...(help && !readOnly && { help }),
});

const translated = (own: Language, others: Language[], readOnly: boolean) =>
  others.map(
    (language, index): Property => ({
      key: LABELS + language,
      label: capital(languageName(language)),
      group: "translations",
      type: "text",
      readOnly,
      // Once is enough.
      ...(index === others.length - 1 &&
        !readOnly && { help: t.common.untranslated(languageName(own)) }),
    }),
  );

export const nameValues = (labels: Labels, prefix = LABELS): Record<string, Value> =>
  Object.fromEntries(Object.entries(labels).map(([language, name]) => [prefix + language, name]));

/** The names once this property is changed. `null` when it is not one of them. */
export function renamed(
  labels: Labels,
  key: string,
  value: Value,
  prefix = LABELS,
): Labels | null {
  if (!key.startsWith(prefix)) return null;
  return { ...labels, [key.slice(prefix.length)]: String(value ?? "") };
}

/** Names changed in the diagram while others were being typed here: both are kept. */
export function useNamedElsewhere(labels: Labels, follow: (changed: Labels) => void) {
  const [known, setKnown] = useState(labels);
  if (known === labels) return;
  setKnown(labels);
  const changed = Object.entries(labels).filter(
    ([language, name]) => known[language as Language] !== name,
  );
  if (changed.length > 0) follow(Object.fromEntries(changed));
}

/** Only when there are other languages. */
export const translations = (tenant: TenantAccess) =>
  translationsIn(languagesOf(tenant).slice(1));
export const newTranslations = (tenant: TenantAccess) => translationsIn(otherLanguages(tenant));
const translationsIn = (others: Language[]) =>
  others.length > 0 ? [{ key: "translations", label: t.objects.translations }] : [];

/** What the server refuses, next to the property it is about. */
export function errorsOf(error: unknown, properties: Property[]): Record<string, string> {
  return Object.fromEntries(
    properties.flatMap(({ key }) => {
      const problem = problemOf(error, key);
      return problem ? [[key, problem]] : [];
    }),
  );
}

/** What it refuses, when it is about none of them. */
export function OtherError({ error, properties }: { error: unknown; properties: Property[] }) {
  const field = error instanceof ApiError ? error.field : null;
  const told = field && properties.some(({ key }) => key === field);
  useReveal(Boolean(error) && !told);
  return told ? null : <ErrorNote error={error} />;
}

/** Asks before something is deleted for good. */
export function Deletion({
  name,
  what,
  children,
  off = null,
  error,
  busy,
  onConfirm,
  onArchive,
  onClose,
}: {
  name: string;
  /** Of the button, e.g. "Supprimer le champ". */
  what: string;
  children: ReactNode;
  /** What the server already says would refuse it. */
  off?: Action<string>["off"];
  error: unknown;
  busy: boolean;
  onConfirm: () => void;
  /** What can be done instead, when other settings rely on it. */
  onArchive?: () => void;
  onClose: () => void;
}) {
  const reason = error instanceof ApiError ? error.reason : (off as Reason | null);
  if (reason?.reason === "setting_used") {
    return (
      <Dialog title={t.guards.kept(name)} onClose={onClose}>
        <p>{t.guards.reliedOn}</p>
        <Uses uses={reason.used_by} />
        {onArchive && <p className="muted">{t.guards.archiveInstead}</p>}
        <div className="row">
          {onArchive && (
            <Button primary busy={busy} onClick={onArchive}>
              {t.common.archive}
            </Button>
          )}
          <Button onClick={onClose}>{t.common.close}</Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog title={t.common.deleting(name)} onClose={onClose}>
      <p>
        {children} {t.common.noWayBack}
      </p>
      <ErrorNote error={error} />
      <div className="row">
        <Button danger primary busy={busy} onClick={onConfirm}>
          {what}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

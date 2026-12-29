import type { ReactNode } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import { languagesOf } from "../../../core/NameInputs.tsx";
import { SettingsLockText } from "../../../core/SettingsLock.tsx";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { problemOf } from "../../../i18n/messages.ts";
import { capital, languageName } from "../../../i18n/words.ts";
import {
  type Property,
  PropertyGrid,
  type PropertyGridProps,
  type Value,
} from "../../../property-grid/index.ts";
import { Button, Dialog, ErrorNote, LOCK_NOTE } from "../../../ui/controls.tsx";
import { isOwn } from "./ownLists.ts";

type Props = Omit<PropertyGridProps, "texts" | "locale" | "notice"> & {
  /** Why nothing can be changed. */
  lock?: ReactNode;
  /** What to know about the subject. */
  warning?: string | undefined;
  /** What was just done. */
  done?: string | null | undefined;
};

/** The property grid, with the words of the CRM. */
export function Grid({ lock, warning, done, ...props }: Props) {
  const notices = [
    done && <span key="done">{done}</span>,
    warning && <span key="warning">{warning}</span>,
    lock && (
      <span key="lock" id={LOCK_NOTE}>
        {lock}
      </span>
    ),
  ].filter(Boolean);
  return (
    <PropertyGrid
      {...props}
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
  const { tenant } = useTenant();
  const fieldLock = useFieldLock();
  if (isOwn(table)) return fieldLock;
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

const PREFIX = "labels.";

/** A name in each language: the one of the tenant first, then its translations. */
export function nameProperties(tenant: TenantAccess, readOnly: boolean, help?: string): Property[] {
  const [own, ...others] = languagesOf(tenant);
  return [
    {
      key: PREFIX + own,
      label: t.common.name,
      group: "general",
      type: "text",
      required: true,
      readOnly,
      ...(help && !readOnly && { help }),
    },
    ...others.map(
      (language, index): Property => ({
        key: PREFIX + language,
        label: capital(languageName(language)),
        group: "translations",
        type: "text",
        readOnly,
        // Once is enough.
        ...(index === others.length - 1 &&
          !readOnly && { help: t.common.untranslated(languageName(own)) }),
      }),
    ),
  ];
}

export const nameValues = (labels: Labels): Record<string, Value> =>
  Object.fromEntries(Object.entries(labels).map(([language, name]) => [PREFIX + language, name]));

/** The names once this property is changed. `null` when it is not one of them. */
export function renamed(labels: Labels, key: string, value: Value): Labels | null {
  if (!key.startsWith(PREFIX)) return null;
  return { ...labels, [key.slice(PREFIX.length)]: String(value ?? "") };
}

/** Only when there are other languages. */
export const translations = (tenant: TenantAccess) =>
  languagesOf(tenant).length > 1 ? [{ key: "translations", label: t.objects.translations }] : [];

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
  return told ? null : <ErrorNote error={error} />;
}

/** Asks before something is deleted for good. */
export function Deletion({
  name,
  what,
  children,
  error,
  busy,
  onConfirm,
  onClose,
}: {
  name: string;
  /** Of the button, e.g. "Supprimer le champ". */
  what: string;
  children: ReactNode;
  error: unknown;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={t.common.deleting(name)} onClose={onClose}>
      <p>
        {children} {t.common.noWayBack}
      </p>
      <ErrorNote error={error} />
      <div className="row">
        <Button primary busy={busy} onClick={onConfirm}>
          {what}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

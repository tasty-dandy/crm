import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { LockNote } from "../../ui/controls.tsx";
import { type RecordKind, writeOf } from "./kind.ts";

/** Whether the records of a type cannot be changed, by this person or by anyone. */
export function useRecordLock(kind: RecordKind<string>) {
  const { tenant, can } = useTenant();
  return tenant.records_locked || !can(writeOf(kind));
}

/** Tells why. `what` is what the person wants to do, before saying whom to ask. */
export function RecordLockNote({ what }: { what: string }) {
  const { tenant } = useTenant();
  if (tenant.records_locked) {
    return (
      <LockNote title={t.environments.recordsLocked}>{t.environments.recordsLockedHelp}</LockNote>
    );
  }
  return <LockNote title={t.common.readOnly}>{t.common.askAccess(what, tenant.name)}</LockNote>;
}

/** What the module of an object says of its records, when they came with it. */
import type { ExtendedOwnRecord } from "../../api/types/ExtendedOwnRecord.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button } from "../../ui/controls.tsx";
import { useTablesOf } from "../linked/tables.ts";
import { apiOf, propertiesOf } from "../records/kind.ts";
import { useRecordChange } from "../records/queries.ts";
import type { useRecordState } from "../records/RecordPage.tsx";
import { useOwnModules } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { ofModule } from "./delivered.ts";
import type { OwnDetail, OwnKind } from "./kind.ts";

/** In a test environment: whether a record goes to production. */
export function Origin({ record: { delivered } }: { record: Pick<ExtendedOwnRecord, "delivered"> }) {
  const texts = t.reference;
  if (!delivered) return <span className="chip prospect">{texts.test}</span>;
  return (
    <span className="chips">
      <span className="chip module">{texts.module}</span>
      {delivered.changed && <span className="chip prospect">{texts.changedInTest}</span>}
    </span>
  );
}

/** Under its name: the module that it came with. */
export function DeliveredBy({ kind, record }: { kind: OwnKind; record: OwnDetail }) {
  const module = useOwnModules().data?.find(({ key }) => key === kind.made!.module);
  if (!record.delivered || !module) return null;
  return (
    <p className="muted">
      {t.reference.deliveredBy(named(module.labels))}
      {record.archived_at && ` ${t.reference.notBack}`}
    </p>
  );
}

export function useTakingBack(kind: OwnKind, { id, version }: OwnDetail) {
  const { perform } = useTenant();
  return useRecordChange<ScreenAction, unknown>(kind, (action) =>
    perform(action, "POST", `${apiOf(kind)}/${id}/delivered`, { version }),
  );
}

/** What people changed since, and the way back. */
export function Changed({
  kind,
  record,
  schemas,
  state,
  taking,
}: {
  kind: OwnKind;
  record: OwnDetail;
  schemas: ExtendedSchema[];
  state: ReturnType<typeof useRecordState>;
  taking: ReturnType<typeof useTakingBack>;
}) {
  const { production } = useTenant();
  const texts = t.reference;
  const linked = useTablesOf(kind);
  const takeBack = state.actions.of("take_back");
  if (!record.delivered?.changed) return null;
  return (
    <div className="banner plain">
      <div>
        <strong>{production ? texts.changedInCopy : texts.changed}</strong> {texts.ofModule}
        <ul>
          {ofModule(record, propertiesOf(kind, schemas), schemas, linked).map(({ key, label, text }) => (
            <li key={key}>
              {label}
              {t.common.colon}
              {text}
            </li>
          ))}
        </ul>
      </div>
      {!state.frozen && takeBack && (
        <Button
          writes
          locked={takeBack.off !== null}
          busy={taking.isPending}
          onClick={() => taking.mutate(takeBack)}
        >
          {named(takeBack.names)}
        </Button>
      )}
    </div>
  );
}

import { type ReactNode, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../api/error.ts";
import type { Field } from "../../api/types/Field.ts";
import type { ListingColumn } from "../../api/types/ListingColumn.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { useBlockFields, useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { Icon, type IconName } from "../../ui/Icon.tsx";
import { type Color, IconTile } from "../../ui/tiles.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { InThePast } from "../schemas/Withdrawn.tsx";
import { ChooseAnother } from "./ChooseAnother.tsx";
import { type AnyRecord, archiveOf, propertiesOf, type RecordKind, titleOf } from "./kind.ts";
import { useListing } from "./listing.ts";
import { RecordLockNote, usePause, useRecordLock } from "./lock.tsx";
import { useArchive, useRecord } from "./queries.ts";
import { Refusal } from "./Refusal.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

export interface RecordProps<Detail> {
  record: Detail;
  /** Time at which it is shown, unless it is now. */
  at: string | null;
  schemas: ExtendedSchema[];
}

/** With what the server puts at the top of the page, in its order. */
export interface PageProps<Detail> extends RecordProps<Detail> {
  head: ListingColumn[];
}

/** Reads the record named by the address, then shows it. */
export function RecordPage<Detail extends AnyRecord>({
  kind,
  children,
}: {
  kind: RecordKind<string>;
  children: (props: PageProps<Detail>) => ReactNode;
}) {
  const id = useParams()["id"]!;
  const [params] = useSearchParams();
  const at = params.get("at");
  const { path } = useTenant();
  const record = useRecord<Detail>(kind, id, at);
  const schemas = useSchemas();
  const listing = useListing(kind);
  const error = record.error ?? schemas.error ?? listing.error;
  // A wrong address, an unknown record and that of another tenant look alike.
  const unknown = error instanceof ApiError && (error.status === 404 || error.status === 400);
  return (
    <div className="stack">
      <BackLink to={path(kind.path)}>{titleOf(kind)}</BackLink>
      {record.data && schemas.data && listing.data ? (
        <InThePast value={at !== null}>
          {children({ record: record.data, at, schemas: schemas.data, head: listing.data.head })}
        </InThePast>
      ) : unknown ? (
        <div className="card centered">
          <h2>{kind.texts.unknown}</h2>
          <p className="muted">{kind.texts.unknownHelp}</p>
        </div>
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => {
            void record.refetch();
            void schemas.refetch();
            void listing.refetch();
          }}
        />
      ) : (
        <Loading />
      )}
    </div>
  );
}

/** Archiving a record, and what must be known about its state. */
export function useRecordState(kind: RecordKind<string>, record: AnyRecord, at: string | null) {
  const { can } = useTenant();
  const paused = usePause();
  const archiving = useArchive(kind, record.id);
  // Can be undone at once.
  const [justArchived, setJustArchived] = useState(false);
  const archived = record.archived_at !== null;
  return {
    archiving,
    justArchived,
    archived,
    archive: (value: boolean) =>
      archiving.mutate(value, { onSuccess: () => setJustArchived(value) }),
    /** Past or archived: nothing can be changed. */
    frozen: at !== null || archived,
    locked: useRecordLock(kind),
    paused,
    mayArchive: !paused && can(archiveOf(kind)),
  };
}

type State = ReturnType<typeof useRecordState>;

/** What is said above a record: its state, and what may not be done. */
export function RecordNotices({
  kind,
  record,
  at,
  state,
  schemas,
  error,
}: RecordProps<AnyRecord> & { kind: RecordKind<string>; state: State; error?: unknown }) {
  const { tenant, path } = useTenant();
  const { archived, archiving, locked, paused, mayArchive } = state;
  return (
    <>
      {at !== null ? (
        <div className="banner dark">
          <span>
            <strong>{t.records.asItWas}</strong>
            {t.common.colon}
            {moment(at)}
          </span>
          <LinkButton to={path(`${kind.path}/${record.id}`)}>{t.records.backToToday}</LinkButton>
        </div>
      ) : archived ? (
        <output className="banner warm">
          <Icon name="box" size={20} />
          <span>
            <strong>{kind.texts.archived}</strong> {t.records.outOfList}
          </span>
          <Button
            writes
            locked={!mayArchive}
            busy={archiving.isPending}
            onClick={() => state.archive(false)}
          >
            {state.justArchived ? t.common.cancel : t.common.restore}
          </Button>
        </output>
      ) : (
        locked && <RecordLockNote what={kind.texts.toEdit} />
      )}
      {at === null && !mayArchive && !paused && (archived || !locked) && (
        <LockNote title={t.records.archiveLocked}>
          {t.common.askAccess(t.records.toArchive, tenant.name)}
        </LockNote>
      )}
      <Refusal kind={kind} error={error ?? archiving.error} fields={propertiesOf(kind, schemas)} />
    </>
  );
}

/** Archive and edit, next to the name. */
export function RecordActions({
  kind,
  id,
  state,
}: {
  kind: RecordKind<string>;
  id: string;
  state: State;
}) {
  const { path } = useTenant();
  if (state.frozen) return null;
  return (
    <div className="row">
      <Button
        writes
        locked={!state.mayArchive}
        busy={state.archiving.isPending}
        onClick={() => state.archive(true)}
      >
        {t.common.archive}
      </Button>
      <LinkButton writes to={path(`${kind.path}/${id}/modifier`)} locked={state.locked}>
        {t.common.edit}
      </LinkButton>
    </div>
  );
}

/** The section of the properties the tenant added. */
export function RecordProperties({
  kind,
  record,
  schemas,
  frozen,
}: {
  kind: RecordKind<string>;
  record: AnyRecord;
  schemas: ExtendedSchema[];
  /** Past or archived: nothing can be changed. */
  frozen: boolean;
}) {
  const { tenant, path } = useTenant();
  const locked = useRecordLock(kind);
  const fields = propertiesOf(kind, schemas);
  const shown = useBlockFields(fields);
  const title = useBlockTitle(t.records.propertiesOf(tenant.name));
  /** Another value is being chosen there. */
  const [choosing, setChoosing] = useState<Field | null>(null);
  return (
    <section className="card stack">
      <h2>{title}</h2>
      {fields.some((field) => !field.archived_at) ? (
        <ExtendedValues
          fields={shown}
          values={record.extended}
          schemas={schemas}
          onChoose={frozen || locked ? undefined : setChoosing}
        />
      ) : (
        <p className="muted">
          {t.records.noProperties}{" "}
          <Link to={path(`objets/${kind.one}`)}>{t.records.seeProperties}</Link>
        </p>
      )}
      {choosing && (
        <ChooseAnother
          kind={kind}
          record={record}
          schemas={schemas}
          label={named(choosing.labels)}
          onClose={() => setChoosing(null)}
        >
          {({ draft, setExtended, error }) => (
            <ExtendedInput
              fields={[choosing]}
              drafts={draft.extended}
              onChange={setExtended}
              schemas={schemas}
              error={error}
              path="extended"
            />
          )}
        </ChooseAnother>
      )}
    </section>
  );
}

export function Fact({
  icon,
  color,
  label,
  value,
}: {
  icon: IconName;
  color: Color;
  label: string;
  value: ReactNode;
}) {
  return (
    <div className="fact">
      <IconTile icon={icon} color={color} />
      <div className="lines">
        <dt>{label}</dt>
        <dd>{value || <span className="plain muted">{t.common.notFilled}</span>}</dd>
      </div>
    </div>
  );
}

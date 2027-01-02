import { type ReactNode, useState } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router";
import { ApiError, isRefused } from "../../api/error.ts";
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
import { MenuButton, type MenuItem } from "../../ui/Menu.tsx";
import { type Color, IconTile } from "../../ui/tiles.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { MaskedIn } from "../schemas/Masked.tsx";
import { RefusedChanges, WithChanges } from "../schemas/Pending.tsx";
import { ToRecord } from "../schemas/FieldText.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { nameText } from "../schemas/values.ts";
import { InThePast } from "../schemas/Withdrawn.tsx";
import { Anonymised } from "./Anonymised.tsx";
import { ChooseAnother } from "./ChooseAnother.tsx";
import { actionOf, useRecordActions } from "./actions.tsx";
import { type AnyRecord, propertiesOf, type RecordKind, titleOf } from "./kind.ts";
import { useListing } from "./listing.ts";
import { RecordLockNote, usePause, useRecordLock } from "./lock.tsx";
import { mergeAddress } from "./merging/address.ts";
import { MergedNote } from "./merging/Merged.tsx";
import { useMerged } from "./merging/queries.ts";
import { useArchive, useRecord, useSources } from "./queries.ts";
import { Refusal } from "./Refusal.tsx";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";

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
  const actions = useRecordActions(kind, id);
  const error = record.error ?? schemas.error ?? listing.error ?? actions.error;
  // A wrong address, an unknown record and that of another tenant look alike.
  const unknown = error instanceof ApiError && (error.status === 404 || error.status === 400);
  return (
    <div className="stack">
      <BackLink to={path(kind.path)}>{titleOf(kind)}</BackLink>
      {record.data && schemas.data && listing.data && actions.data ? (
        <InThePast value={at !== null}>
          <MaskedIn value={at === null ? { kind, id, reveal: actionOf(actions.data, "reveal") } : null}>
            <WithChanges kind={kind} id={id} now={at === null}>
              {children({ record: record.data, at, schemas: schemas.data, head: listing.data.head })}
            </WithChanges>
          </MaskedIn>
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
            void actions.refetch();
          }}
        />
      ) : (
        <Loading />
      )}
    </div>
  );
}

/** What can be done with a record, and what must be known about its state. */
export function useRecordState(kind: RecordKind<string>, record: AnyRecord, at: string | null) {
  const paused = usePause();
  const actions = useRecordActions(kind, record.id).data;
  const archiving = useArchive(kind, record.id);
  // Can be undone at once.
  const [justArchived, setJustArchived] = useState(false);
  const archived = record.archived_at !== null;
  const turning = actionOf(actions, archived ? "restore" : "archive");
  const merged = useMerged(kind, record.id, archived).data;
  return {
    /** The record that stands for this one, if it was merged. */
    merged,
    /** Each one only if it is there, whatever the person may do. */
    actions: {
      turning,
      edit: actionOf(actions, "edit"),
      of: (key: string) => actionOf(actions, key),
    },
    archiving,
    justArchived,
    archived,
    /** Archives it, or brings it back. */
    turn: () =>
      turning && archiving.mutate(turning, { onSuccess: () => setJustArchived(!archived) }),
    /** Past or archived: nothing can be changed. */
    frozen: at !== null || archived,
    locked: useRecordLock(kind),
    paused,
    mayArchive: !turning?.off,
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
  const { archived, archiving, locked, merged, paused, mayArchive } = state;
  const { turning } = state.actions;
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
      ) : merged ? (
        <MergedNote kind={kind} merged={merged} />
      ) : record.anonymised_at ? (
        <Anonymised at={record.anonymised_at} by={null} />
      ) : archived ? (
        <output className="banner warm">
          <Icon name="box" size={20} />
          <span>
            <strong>{kind.texts.archived}</strong> {t.records.outOfList}
          </span>
          {turning && (
            <Button
              writes
              locked={turning.off !== null}
              busy={archiving.isPending}
              onClick={state.turn}
            >
              {state.justArchived ? t.common.cancel : named(turning.names)}
            </Button>
          )}
        </output>
      ) : (
        locked &&
        // Some can still change one of its specializations.
        state.actions.edit?.off !== null && <RecordLockNote what={kind.texts.toEdit} />
      )}
      {at === null && !record.anonymised_at && !mayArchive && !paused && (archived || !locked) && (
        <LockNote title={t.records.archiveLocked}>
          {t.common.askAccess(t.records.toArchive, tenant.name)}
        </LockNote>
      )}
      {isRefused(archiving.error, "duplicate") && <strong>{t.duplicates.notRestored}</strong>}
      <RefusedChanges />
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
  const { turning, edit } = state.actions;
  if (state.frozen) return null;
  return (
    <div className="row">
      {turning && (
        <Button
          writes
          locked={turning.off !== null}
          busy={state.archiving.isPending}
          onClick={state.turn}
        >
          {named(turning.names)}
        </Button>
      )}
      {edit && (
        <LinkButton
          writes
          to={path(`${kind.path}/${id}/modifier`)}
          locked={edit.off !== null}
        >
          {named(edit.names)}
        </LinkButton>
      )}
    </div>
  );
}

/** « ⋯ »: what is rarely done with a record. `more`: what only some types have. */
export function RecordMenu({
  kind,
  id,
  name,
  state,
  more = [],
  note,
}: {
  kind: RecordKind<string>;
  id: string;
  name: string;
  state: State;
  more?: MenuItem[];
  note?: string | null;
}) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const merge = state.actions.of("merge");
  const why = merge?.off ? textOf(merge.off as Reason) : null;
  return (
    <MenuButton
      title={name}
      items={[
        ...(merge
          ? [
              {
                key: merge.key,
                label: named(merge.names),
                disabled: merge.off !== null,
                onSelect: () => void navigate(path(mergeAddress(`${kind.path}/${id}`))),
              },
            ]
          : []),
        ...more,
      ]}
      // Both are off for the same reason, when they are.
      note={why ?? note}
    />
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
  // Nothing tells what it had given then.
  const past = useSearchParams()[0].has("at");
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
      {!past && <Gave kind={kind} id={record.id} />}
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

/** « A donné »: the records that come from this one. Nothing without any. */
function Gave({ kind, id }: { kind: RecordKind<string>; id: string }) {
  const gave = useSources(kind, id).data?.gave ?? [];
  if (gave.length === 0) return null;
  return (
    <dl className="facts">
      <div className="full">
        <dt>{t.records.sources.gave}</dt>
        <dd>
          <ul className="gave">
            {gave.map((one) => (
              <li key={one.id}>
                <ToRecord target={one.target} id={one.id}>
                  {nameText(one)}
                </ToRecord>{" "}
                <small className="muted">{ownName(one.one)}</small>
              </li>
            ))}
          </ul>
        </dd>
      </div>
    </dl>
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

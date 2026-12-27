import { type ReactNode, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../api/client.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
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
import { useSchemas } from "../schemas/queries.ts";
import { type AnyRecord, archiveOf, propertiesOf, type RecordKind, writeOf } from "./kind.ts";
import { useArchive, useRecord } from "./queries.ts";
import { Refusal } from "./Refusal.tsx";

export interface RecordProps<Detail> {
  record: Detail;
  /** Time at which it is shown, unless it is now. */
  at: string | null;
  schemas: SchemaDetail[];
}

/** Reads the record named by the address, then shows it. */
export function RecordPage<Detail extends AnyRecord>({
  kind,
  children,
}: {
  kind: RecordKind<string>;
  children: (props: RecordProps<Detail>) => ReactNode;
}) {
  const id = useParams()["id"]!;
  const [params] = useSearchParams();
  const at = params.get("at");
  const { path } = useTenant();
  const record = useRecord<Detail>(kind, id, at);
  const schemas = useSchemas();
  const error = record.error ?? schemas.error;
  // A wrong address, an unknown record and that of another tenant look alike.
  const unknown = error instanceof ApiError && (error.status === 404 || error.status === 400);
  return (
    <div className="stack">
      <BackLink to={path(kind.path)}>{kind.texts.all}</BackLink>
      {record.data && schemas.data ? (
        children({ record: record.data, at, schemas: schemas.data })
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
    locked: !can(writeOf(kind)),
    mayArchive: can(archiveOf(kind)),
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
  const { archived, archiving, locked, mayArchive } = state;
  return (
    <>
      {at !== null ? (
        <div className="banner dark">
          <span>
            <strong>Fiche telle qu'elle était</strong> : {moment(at)}
          </span>
          <LinkButton to={path(`${kind.path}/${record.id}`)}>Revenir à aujourd'hui</LinkButton>
        </div>
      ) : archived ? (
        <output className="banner warm">
          <Icon name="box" size={20} />
          <span>
            <strong>{kind.texts.archived}</strong> Il n'apparaît plus dans la liste.
          </span>
          <Button
            locked={!mayArchive}
            busy={archiving.isPending}
            onClick={() => state.archive(false)}
          >
            {state.justArchived ? "Annuler" : "Restaurer"}
          </Button>
        </output>
      ) : (
        locked && (
          <LockNote title="Lecture seule.">
            {kind.texts.readOnly}, demandez l'accès à un administrateur de {tenant.name}.
          </LockNote>
        )
      )}
      {at === null && !mayArchive && (archived || !locked) && (
        <LockNote title="Archivage réservé.">
          Pour archiver ou restaurer, demandez l'accès à un administrateur de {tenant.name}.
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
        locked={!state.mayArchive}
        busy={state.archiving.isPending}
        onClick={() => state.archive(true)}
      >
        Archiver
      </Button>
      <LinkButton to={path(`${kind.path}/${id}/modifier`)} locked={state.locked}>
        Modifier
      </LinkButton>
    </div>
  );
}

/** The section of the properties the tenant added. */
export function RecordProperties({
  kind,
  record,
  schemas,
}: {
  kind: RecordKind<string>;
  record: AnyRecord;
  schemas: SchemaDetail[];
}) {
  const { tenant, path } = useTenant();
  const fields = propertiesOf(kind, schemas);
  return (
    <section className="card stack">
      <h2>Propriétés de {tenant.name}</h2>
      {fields.some((field) => !field.archived_at) ? (
        <ExtendedValues fields={fields} values={record.extended} schemas={schemas} />
      ) : (
        <p className="muted">
          Aucune pour l'instant.{" "}
          <Link to={path(`proprietes?table=${kind.name}`)}>Voir les propriétés</Link>
        </p>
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
        <dd>{value || <span className="plain muted">Non renseigné</span>}</dd>
      </div>
    </div>
  );
}

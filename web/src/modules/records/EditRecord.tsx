import { type ReactNode, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { ApiError } from "../../api/client.ts";
import type { Event } from "../../api/types/Event.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  problemOf,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { authorOf, differences, same } from "./changes.ts";
import { draftOf, inputOf, isTouched, merge, type RecordDraft } from "./form.ts";
import { type AnyRecord, propertiesOf, type RecordKind, type Words, writeOf } from "./kind.ts";
import { useRecord, useSave } from "./queries.ts";
import { Refusal, useFocusOnRefusal } from "./Refusal.tsx";

/** What the own fields of a record are drawn with. */
export interface FormTools<Key extends string, Detail> {
  /** The record as last read. */
  base: Detail;
  draft: RecordDraft<Key>;
  set: (key: Key, value: string) => void;
  /** A line of text, with its label and its error. */
  text: (key: Key, type?: string) => ReactNode;
  problem: (key: Key) => string | null;
}

interface Props<Key extends string, Detail> {
  kind: RecordKind<Key>;
  nameOf: (record: Detail) => string;
  own?: Words<Key>["own"];
  children: (tools: FormTools<Key, Detail>) => ReactNode;
}

/** The page where the fields of a record are changed. */
export function EditRecord<Key extends string, Detail extends AnyRecord>(
  props: Props<Key, Detail>,
) {
  const { kind, nameOf } = props;
  usePageTitle(kind.texts.edit);
  const { id } = useParams();
  const { path } = useTenant();
  const record = useRecord<Detail>(kind, id!);
  const schemas = useSchemas();
  const error = record.error ?? schemas.error;
  return (
    <div className="stack">
      <BackLink to={path(`${kind.path}/${id}`)}>
        {record.data ? nameOf(record.data) : "La fiche"}
      </BackLink>
      <div className="page-title">
        <IconTile icon={kind.icon} color={kind.color} size="large" />
        <h1>{kind.texts.edit}</h1>
      </div>
      {/* Starts from what the server has now, not from what was read before. */}
      {record.data && record.isFetchedAfterMount && schemas.data ? (
        <Form key={id} {...props} initial={record.data} schemas={schemas.data} />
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

/** The record saved by someone else during the edit, and who did it. */
interface Conflict<Detail> {
  latest: Detail;
  authors: string[];
}

function Form<Key extends string, Detail extends AnyRecord>({
  kind,
  own,
  children,
  initial,
  schemas,
}: Props<Key, Detail> & { initial: Detail; schemas: SchemaDetail[] }) {
  const { tenant, api, can, path } = useTenant();
  const { id } = initial;
  const navigate = useNavigate();
  const fields = propertiesOf(kind, schemas);

  // The record these changes are made on.
  const [base, setBase] = useState(initial);
  const [draft, setDraft] = useState(() => draftOf(kind, initial, fields, schemas));
  const [conflict, setConflict] = useState<Conflict<Detail> | null>(null);

  const baseDraft = draftOf(kind, base, fields, schemas);
  const unsaved = useUnsavedChanges(!same(baseDraft, draft));
  const save = useSave(kind, id, () => {
    unsaved.release();
    void navigate(path(`${kind.path}/${id}`));
  });
  // Reads what the other person saved.
  const compare = useAction({
    mutationFn: async (): Promise<Conflict<Detail>> => {
      const [latest, history] = await Promise.all([
        api<Detail>("GET", `/${kind.name}/${id}`),
        api<Event[]>("GET", `/${kind.name}/${id}/history`),
      ]);
      const since = Date.parse(base.updated_at);
      // Those that change its version.
      const kinds = ["updated", "archived", "restored"].map((what) => `${kind.one}.${what}`);
      const authors = history
        .filter((event) => Date.parse(event.occurred_at) > since && kinds.includes(event.kind))
        .map(authorOf);
      return { latest, authors: [...new Set(authors)] };
    },
    onSuccess: setConflict,
  });
  const form = useFocusOnRefusal(save.error);
  const locked = !can(writeOf(kind));
  const busy = save.isPending || compare.isPending;
  const clash = save.error instanceof ApiError && save.error.status === 409;

  const set = (key: Key, value: string) => setDraft({ ...draft, [key]: value });
  const problem = (key: Key) => problemOf(save.error, key);
  const text = (key: Key, type = "text") => (
    <TextInput
      label={kind.labels[key]}
      type={type}
      optional={!kind.required.includes(key)}
      required={kind.required.includes(key)}
      value={draft[key]}
      onChange={(value) => set(key, value)}
      error={problem(key)}
    />
  );

  return (
    <form
      ref={form}
      className="stack edit"
      onSubmit={(event) => {
        event.preventDefault();
        if (busy || locked || conflict) return;
        save.mutate(
          { version: base.version, input: inputOf(kind, draft, fields, schemas) },
          {
            onError: (error) => {
              if (error instanceof ApiError && error.status === 409) compare.mutate();
            },
          },
        );
      }}
    >
      {locked && (
        <LockNote title="Lecture seule.">
          {kind.texts.readOnly}, demandez l'accès à un administrateur de {tenant.name}.
        </LockNote>
      )}
      {conflict && (
        <ConflictNote
          kind={kind}
          conflict={conflict}
          lines={differences(kind, base, conflict.latest, { schemas, fields, own }).map((line) => ({
            ...line,
            touched: isTouched(baseDraft, draft, line.key),
          }))}
          wasArchived={Boolean(base.archived_at)}
          onMerge={() => {
            const theirs = draftOf(kind, conflict.latest, fields, schemas);
            setDraft(merge(kind, baseDraft, draft, theirs));
            setBase(conflict.latest);
            setConflict(null);
            save.reset();
          }}
        />
      )}
      <section className="card stack">
        <h2>Informations</h2>
        {children({ base, draft, set, text, problem })}
      </section>
      {fields.some((field) => !field.archived_at) && (
        <section className="card stack">
          <h2>Propriétés de {tenant.name}</h2>
          <ExtendedInput
            fields={fields}
            drafts={draft.extended}
            onChange={(extended) => setDraft({ ...draft, extended })}
            schemas={schemas}
            error={save.error}
            path="extended"
          />
        </section>
      )}
      {!clash && <Refusal kind={kind} error={save.error} fields={fields} />}
      <ErrorNote error={compare.error} />
      {conflict && <p>Reprenez d'abord les changements signalés en haut de la page.</p>}
      <div className="row">
        <Button type="submit" primary locked={locked} idle={conflict !== null} busy={busy}>
          Enregistrer la fiche
        </Button>
        <LinkButton to={path(`${kind.path}/${id}`)}>Annuler</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}

function ConflictNote({
  kind,
  conflict: { latest, authors },
  lines,
  wasArchived,
  onMerge,
}: {
  kind: RecordKind<string>;
  conflict: Conflict<AnyRecord>;
  lines: { key: string; label: string; text: string; touched: boolean }[];
  wasArchived: boolean;
  onMerge: () => void;
}) {
  const who = new Intl.ListFormat("fr-FR").format(authors);
  const title =
    authors.length === 0
      ? "Cette fiche a changé pendant que vous écriviez"
      : `${who} ${authors.length > 1 ? "ont" : "a"} modifié cette fiche pendant que vous écriviez`;
  return (
    // Brought into view: the button pressed is at the other end of the page.
    <div
      role="alert"
      className="banner alert"
      ref={(element) => element?.scrollIntoView({ block: "center" })}
    >
      <div>
        <strong>{title}</strong>
        <ul>
          {Boolean(latest.archived_at) !== wasArchived && (
            <li>{latest.archived_at ? kind.texts.nowArchived : kind.texts.nowRestored}</li>
          )}
          {lines.map((line) => (
            <li key={line.key}>
              {line.label} : {line.text}
              {line.touched && " (vous l'avez changé aussi : votre saisie sera gardée)"}
            </li>
          ))}
        </ul>
        <p>Votre saisie est conservée, rien n'est encore enregistré.</p>
      </div>
      <Button onClick={onMerge}>
        {authors.length > 1
          ? "Reprendre leurs changements et garder ma saisie"
          : "Reprendre son changement et garder ma saisie"}
      </Button>
    </div>
  );
}

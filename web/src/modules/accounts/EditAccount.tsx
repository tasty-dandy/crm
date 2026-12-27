import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { ApiError } from "../../api/client.ts";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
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
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { authorOf, differences, same } from "./changes.ts";
import { draftOfAccount, inputOfDraft, isTouched, merge } from "./form.ts";
import { OWN_FIELDS, type OwnField, STATUS_OPTIONS } from "./labels.ts";
import { useAccount, useAddressTypeNames, useMemberNames, useOwnerOptions, useSaveAccount, WRITE } from "./queries.ts";
import { Refusal, useFocusOnRefusal } from "./Refusal.tsx";
import { GroupLink } from "./GroupLink.tsx";
import { accountSchema } from "./schema.ts";

export function EditAccount() {
  usePageTitle("Modifier le compte");
  const { id } = useParams();
  const { path } = useTenant();
  const account = useAccount(id!);
  const schemas = useSchemas();
  const error = account.error ?? schemas.error;
  return (
    <div className="stack">
      <BackLink to={path(`comptes/${id}`)}>{account.data?.name ?? "La fiche"}</BackLink>
      <div className="page-title">
        <IconTile icon="building" color="blue" size="large" />
        <h1>Modifier le compte</h1>
      </div>
      {/* Starts from what the server has now, not from what was read before. */}
      {account.data && account.isFetchedAfterMount && schemas.data ? (
        <Form key={id} initial={account.data} schemas={schemas.data} />
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => {
            void account.refetch();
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
interface Conflict {
  latest: AccountDetail;
  authors: string[];
}

function Form({ initial, schemas }: { initial: AccountDetail; schemas: SchemaDetail[] }) {
  const { tenant, api, can, path } = useTenant();
  const { id } = initial;
  const navigate = useNavigate();
  const fields = accountSchema(schemas)?.fields ?? [];
  const member = useMemberNames();
  const addressType = useAddressTypeNames();

  // The record these changes are made on.
  const [base, setBase] = useState(initial);
  const [draft, setDraft] = useState(() => draftOfAccount(initial, fields, schemas));
  const [conflict, setConflict] = useState<Conflict | null>(null);
  const owners = useOwnerOptions(base.assigned_user_id);

  const baseDraft = draftOfAccount(base, fields, schemas);
  const unsaved = useUnsavedChanges(!same(baseDraft, draft));
  const save = useSaveAccount(id, () => {
    unsaved.release();
    void navigate(path(`comptes/${id}`));
  });
  // Reads what the other person saved.
  const compare = useAction({
    mutationFn: async (): Promise<Conflict> => {
      const [latest, history] = await Promise.all([
        api<AccountDetail>("GET", `/accounts/${id}`),
        api<Event[]>("GET", `/accounts/${id}/history`),
      ]);
      const since = Date.parse(base.updated_at);
      const authors = history
        .filter(
          (event) =>
            Date.parse(event.occurred_at) > since && !event.kind.startsWith("account.address"),
        )
        .map(authorOf);
      return { latest, authors: [...new Set(authors)] };
    },
    onSuccess: setConflict,
  });
  const form = useFocusOnRefusal(save.error);
  const locked = !can(WRITE);
  const busy = save.isPending || compare.isPending;
  const clash = save.error instanceof ApiError && save.error.status === 409;

  const text = (key: OwnField, type = "text") => (
    <TextInput
      label={OWN_FIELDS[key]}
      type={type}
      optional={key !== "name"}
      required={key === "name"}
      value={draft[key]}
      onChange={(value) => setDraft({ ...draft, [key]: value })}
      error={problemOf(save.error, key)}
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
          { version: base.version, account: inputOfDraft(draft, fields, schemas) },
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
          Pour modifier les comptes, demandez l'accès à un administrateur de {tenant.name}.
        </LockNote>
      )}
      {conflict && (
        <ConflictNote
          conflict={conflict}
          lines={differences(base, conflict.latest, { schemas, fields, member, addressType }).map((line) => ({
            ...line,
            touched: isTouched(baseDraft, draft, line.key),
          }))}
          wasArchived={Boolean(base.archived_at)}
          onMerge={() => {
            setDraft(merge(baseDraft, draft, draftOfAccount(conflict.latest, fields, schemas)));
            setBase(conflict.latest);
            setConflict(null);
            save.reset();
          }}
        />
      )}
      <section className="card stack">
        <h2>Informations</h2>
        {text("name")}
        <Select
          label={OWN_FIELDS.status}
          value={draft.status}
          onChange={(status) => setDraft({ ...draft, status })}
          options={STATUS_OPTIONS}
        />
        <Select
          label={OWN_FIELDS.assigned_user_id}
          value={draft.assigned_user_id}
          onChange={(assigned_user_id) => setDraft({ ...draft, assigned_user_id })}
          options={owners}
          error={problemOf(save.error, "assigned_user_id")}
        />
        {text("industry")}
        {text("phone", "tel")}
        {text("website")}
        {text("registration_number")}
        {text("vat_number")}
        {base.parent_id && (
          <p>
            {OWN_FIELDS.parent_id} : <GroupLink id={base.parent_id} />
          </p>
        )}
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
      {!clash && <Refusal error={save.error} fields={fields} />}
      <ErrorNote error={compare.error} />
      {conflict && <p>Reprenez d'abord les changements signalés en haut de la page.</p>}
      <div className="row">
        <Button type="submit" primary locked={locked} idle={conflict !== null} busy={busy}>
          Enregistrer la fiche
        </Button>
        <LinkButton to={path(`comptes/${id}`)}>Annuler</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}

function ConflictNote({
  conflict: { latest, authors },
  lines,
  wasArchived,
  onMerge,
}: {
  conflict: Conflict;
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
            <li>{latest.archived_at ? "Le compte est maintenant archivé." : "Le compte est restauré."}</li>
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

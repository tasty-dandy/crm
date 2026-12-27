import { useState } from "react";
import { useNavigate } from "react-router";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { ExtendedAccount } from "../../api/types/ExtendedAccount.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { Status } from "../../api/types/Status.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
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
import { activeOnly, type DraftObject, valuesOf } from "../schemas/values.ts";
import { propertiesOf, writeOf } from "../records/kind.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { ACCOUNTS, STATUS_OPTIONS } from "./kind.ts";
import { useAccountChange, useOwnerOptions } from "./queries.ts";

/** Only asks for the minimum. The rest is completed on the record. */
export function NewAccount() {
  usePageTitle("Nouveau compte");
  const { path } = useTenant();
  const schemas = useSchemas();
  return (
    <div className="stack">
      <BackLink to={path("comptes")}>Comptes</BackLink>
      <div className="page-title">
        <IconTile icon="building" color="blue" size="large" />
        <h1>Nouveau compte</h1>
      </div>
      {schemas.data ? (
        <Form schemas={schemas.data} />
      ) : schemas.error ? (
        <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Form({ schemas }: { schemas: SchemaDetail[] }) {
  const { tenant, user, api, can, path } = useTenant();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [status, setStatus] = useState<Status>("prospect");
  const [owner, setOwner] = useState(user.id);
  const [extended, setExtended] = useState<DraftObject>({});
  const owners = useOwnerOptions(user.id);
  const required = activeOnly(propertiesOf(ACCOUNTS, schemas)).filter((field) => field.required);
  const unsaved = useUnsavedChanges(name !== "" || Object.keys(extended).length > 0);
  const create = useAccountChange(
    (input: AccountInput) => api<ExtendedAccount>("POST", "/accounts", input),
    (account) => {
      unsaved.release();
      void navigate(path(`comptes/${account.id}`), { replace: true });
    },
  );
  const form = useFocusOnRefusal(create.error);
  const locked = !can(writeOf(ACCOUNTS));
  return (
    <form
      ref={form}
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate({
          name,
          status,
          assigned_user_id: owner || null,
          registration_number: null,
          vat_number: null,
          website: null,
          industry: null,
          parent_id: null,
          extended: valuesOf(required, extended, schemas),
        });
      }}
    >
      {locked && (
        <LockNote title="Lecture seule.">
          Pour créer un compte, demandez l'accès à un administrateur de {tenant.name}.
        </LockNote>
      )}
      <TextInput
        label="Nom"
        required
        value={name}
        onChange={setName}
        error={problemOf(create.error, "name")}
      />
      <Select
        label="Statut"
        value={status}
        onChange={(value) => setStatus(value as Status)}
        options={STATUS_OPTIONS}
      />
      <Select
        label="Responsable"
        help="Vous, par défaut."
        value={owner}
        onChange={setOwner}
        options={owners}
        error={problemOf(create.error, "assigned_user_id")}
      />
      <ExtendedInput
        fields={required}
        drafts={extended}
        onChange={setExtended}
        schemas={schemas}
        error={create.error}
        path="extended"
        help={`Demandé par ${tenant.name} pour chaque compte.`}
      />
      <p className="muted">Le reste se complète ensuite, depuis la fiche.</p>
      <Refusal kind={ACCOUNTS} error={create.error} fields={required} />
      <div className="row">
        <Button type="submit" primary locked={locked} busy={create.isPending}>
          Créer le compte
        </Button>
        <LinkButton to={path("comptes")}>Annuler</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}

import { useMemo, useState } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { Address } from "../../api/types/Address.ts";
import type { AddressInput } from "../../api/types/AddressInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Dialog, ErrorNote, problemOf, Select, TextInput } from "../../ui/controls.tsx";
import { countries, country } from "../../ui/format.ts";
import { IconTile } from "../../ui/tiles.tsx";
import { useAccountChange, useAddressTypeNames, useAddressTypes } from "./queries.ts";

interface Props {
  account: AccountDetail;
  /** Past or archived: nothing can be done. */
  frozen: boolean;
  locked: boolean;
}

export function Addresses({ account, frozen, locked }: Props) {
  const [open, setOpen] = useState<{ address?: Address; removing?: boolean } | null>(null);
  const typeName = useAddressTypeNames();
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>Adresses</h2>
        {!frozen && (
          <Button locked={locked} onClick={() => setOpen({})}>
            Ajouter une adresse
          </Button>
        )}
      </div>
      {account.addresses.length === 0 ? (
        <p className="muted">Aucune adresse.</p>
      ) : (
        <ul className="stack tight">
          {account.addresses.map((address) => (
            <li key={address.id} className="row apart">
              <span className="identity">
                <IconTile icon="pin" color="pink" />
                <span className="lines">
                  <span className="muted">{typeName(address.kind)}</span>
                  <strong>{address.line1}</strong>
                  {address.line2 && <span>{address.line2}</span>}
                  <span>
                    {address.postal_code} {address.city}
                  </span>
                  {address.country !== "FR" && <span>{country(address.country)}</span>}
                </span>
              </span>
              {!frozen && (
                <span className="actions">
                  <Button
                    aria-label={`Modifier l'adresse ${address.line1}`}
                    locked={locked}
                    onClick={() => setOpen({ address })}
                  >
                    Modifier
                  </Button>
                  <Button
                    aria-label={`Retirer l'adresse ${address.line1}`}
                    locked={locked}
                    onClick={() => setOpen({ address, removing: true })}
                  >
                    Retirer
                  </Button>
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      {open?.address && open.removing ? (
        <RemoveAddress accountId={account.id} address={open.address} onClose={close} />
      ) : (
        open && <AddressForm accountId={account.id} address={open.address} onClose={close} />
      )}
    </section>
  );
}

const EMPTY = { kind: "", line1: "", line2: "", postal_code: "", city: "", country: "FR" };

function AddressForm({
  accountId,
  address,
  onClose,
}: {
  accountId: string;
  address: Address | undefined;
  onClose: () => void;
}) {
  const { api } = useTenant();
  const countryOptions = useMemo(() => countries(), []);
  const [draft, setDraft] = useState({
    ...EMPTY,
    ...address,
    line2: address?.line2 ?? "",
    postal_code: address?.postal_code ?? "",
  });
  const types = useAddressTypes().data ?? [];
  // An archived type stays on the addresses that have it.
  const offered = types.filter((type) => !type.archived_at || type.key === address?.kind);
  const kind = draft.kind || (offered[0]?.key ?? "");
  const save = useAccountChange(
    (input: AddressInput) =>
      address
        ? api("PUT", `/accounts/${accountId}/addresses/${address.id}`, input)
        : api("POST", `/accounts/${accountId}/addresses`, input),
    onClose,
  );
  const text = (key: "line1" | "line2" | "postal_code" | "city", label: string, optional = false) => (
    <TextInput
      label={label}
      optional={optional}
      required={!optional}
      value={draft[key]}
      onChange={(value) => setDraft({ ...draft, [key]: value })}
      error={problemOf(save.error, key)}
    />
  );
  return (
    <Dialog title={address ? "Modifier l'adresse" : "Ajouter une adresse"} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (save.isPending) return;
          save.mutate({
            kind,
            line1: draft.line1,
            line2: draft.line2 || null,
            postal_code: draft.postal_code || null,
            city: draft.city,
            country: draft.country,
          });
        }}
      >
        <Select
          label="Utilisée pour"
          value={kind}
          onChange={(value) => setDraft({ ...draft, kind: value })}
          options={offered.map((type) => ({ value: type.key, label: type.label }))}
          error={problemOf(save.error, "kind")}
        />
        {text("line1", "Adresse")}
        {text("line2", "Complément", true)}
        {text("postal_code", "Code postal", true)}
        {text("city", "Ville")}
        <Select
          label="Pays"
          value={draft.country}
          onChange={(value) => setDraft({ ...draft, country: value })}
          options={countryOptions}
        />
        <ErrorNote error={save.error} />
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            Enregistrer l'adresse
          </Button>
          <Button onClick={onClose}>Annuler</Button>
        </div>
      </form>
    </Dialog>
  );
}

function RemoveAddress({
  accountId,
  address,
  onClose,
}: {
  accountId: string;
  address: Address;
  onClose: () => void;
}) {
  const { api } = useTenant();
  const remove = useAccountChange(
    () => api("DELETE", `/accounts/${accountId}/addresses/${address.id}`),
    onClose,
  );
  return (
    <Dialog title="Retirer cette adresse ?" onClose={onClose}>
      <p>
        {address.line1}, {address.city}. Elle restera visible dans l'historique.
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          Retirer l'adresse
        </Button>
        <Button onClick={onClose}>Annuler</Button>
      </div>
    </Dialog>
  );
}

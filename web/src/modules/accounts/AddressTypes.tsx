import { useState } from "react";
import type { AddressType } from "../../api/types/AddressType.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  problemOf,
  TextInput,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { readOf } from "../records/kind.ts";
import { ACCOUNTS } from "./kind.ts";
import { useAddressTypeChange, useAddressTypes } from "./queries.ts";

/** What the addresses of the accounts can be used for, changed by administrators. */
export function AddressTypes() {
  const { can } = useTenant();
  return can(readOf(ACCOUNTS)) ? <Section /> : null;
}

const url = (type: AddressType) => `/accounts/address-types/${type.id}`;

function Section() {
  const types = useAddressTypes();
  return (
    <section className="card stack form" aria-labelledby="address-types">
      <h2 id="address-types">Types d'adresse</h2>
      <p className="muted">
        Les choix proposés quand on ajoute une adresse à un compte, dans cet ordre.
      </p>
      {types.data ? (
        <TypeList types={types.data} />
      ) : types.error ? (
        <LoadFailure error={types.error} retry={() => void types.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

function TypeList({ types }: { types: AddressType[] }) {
  const { tenant, api } = useTenant();
  const [open, setOpen] = useState<{ type: AddressType; deleting: boolean } | null>(null);
  const change = useAddressTypeChange((type: AddressType & { to: "archive" | "restore" }) =>
    api("POST", `${url(type)}/${type.to}`),
  );
  const reorder = useAddressTypeChange((ids: string[]) =>
    api("PUT", "/accounts/address-types/order", { types: ids }),
  );
  const locked = !tenant.is_admin;
  const active = types.filter((type) => !type.archived_at);
  const archived = types.filter((type) => type.archived_at);
  const last = active.length === 1;

  function move(index: number, by: 1 | -1) {
    const ids = active.map((type) => type.id);
    const [moved] = ids.splice(index, 1);
    ids.splice(index + by, 0, moved!);
    change.reset();
    reorder.mutate(ids);
  }
  function setArchived(type: AddressType, to: "archive" | "restore") {
    reorder.reset();
    change.mutate({ ...type, to });
  }
  const deleteButton = (type: AddressType, idle = false) => (
    <Button
      aria-label={`Supprimer ${type.label}`}
      locked={locked}
      idle={idle}
      onClick={() => setOpen({ type, deleting: true })}
    >
      Supprimer
    </Button>
  );

  return (
    <>
      <ErrorNote error={reorder.error ?? change.error} />
      <ul className="stack tight">
        {active.map((type, index) => (
          <li key={type.id} className="row apart">
            <strong>{type.label}</strong>
            <span className="actions">
              <Button
                className="square"
                aria-label={`Monter ${type.label}`}
                locked={locked}
                idle={index === 0}
                busy={reorder.isPending}
                onClick={() => move(index, -1)}
              >
                <Icon name="arrowUp" />
              </Button>
              <Button
                className="square"
                aria-label={`Descendre ${type.label}`}
                locked={locked}
                idle={index === active.length - 1}
                busy={reorder.isPending}
                onClick={() => move(index, 1)}
              >
                <Icon name="arrowDown" />
              </Button>
              <Button
                aria-label={`Modifier ${type.label}`}
                locked={locked}
                onClick={() => setOpen({ type, deleting: false })}
              >
                Modifier
              </Button>
              {type.used ? (
                <Button
                  aria-label={`Archiver ${type.label}`}
                  locked={locked}
                  idle={last}
                  busy={change.isPending}
                  onClick={() => setArchived(type, "archive")}
                >
                  Archiver
                </Button>
              ) : (
                deleteButton(type, last)
              )}
            </span>
          </li>
        ))}
      </ul>
      {last && <p className="help">Il faut garder au moins un type.</p>}
      <AddType />
      {archived.length > 0 && (
        <>
          <h3>Types archivés</h3>
          <p className="muted">Les adresses qui les portent les gardent.</p>
          <ul className="stack tight">
            {archived.map((type) => (
              <li key={type.id} className="row apart">
                <span>{type.label}</span>
                <span className="actions">
                  <Button
                    aria-label={`Restaurer ${type.label}`}
                    locked={locked}
                    busy={change.isPending}
                    onClick={() => setArchived(type, "restore")}
                  >
                    Restaurer
                  </Button>
                  {!type.used && deleteButton(type)}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
      {open &&
        (open.deleting ? (
          <DeleteType type={open.type} onClose={() => setOpen(null)} />
        ) : (
          <RenameType type={open.type} onClose={() => setOpen(null)} />
        ))}
    </>
  );
}

function AddType() {
  const { tenant, api } = useTenant();
  const [label, setLabel] = useState("");
  const locked = !tenant.is_admin;
  const add = useAddressTypeChange(
    () => api("POST", "/accounts/address-types", { label }),
    () => setLabel(""),
  );
  const problem = problemOf(add.error, "label");
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!locked && !add.isPending) add.mutate(undefined);
      }}
    >
      <TextInput
        label="Nouveau type"
        placeholder="Exemple : Siège social"
        required
        readOnly={locked}
        value={label}
        onChange={setLabel}
        error={problem}
      />
      {!problem && <ErrorNote error={add.error} />}
      <div className="row">
        <Button type="submit" locked={locked} busy={add.isPending}>
          Ajouter le type
        </Button>
      </div>
    </form>
  );
}

interface DialogProps {
  type: AddressType;
  onClose: () => void;
}

function RenameType({ type, onClose }: DialogProps) {
  const { api } = useTenant();
  const [label, setLabel] = useState(type.label);
  const save = useAddressTypeChange(() => api("PUT", url(type), { label }), onClose);
  const problem = problemOf(save.error, "label");
  return (
    <Dialog title={`Modifier « ${type.label} »`} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate(undefined);
        }}
      >
        <TextInput
          label="Nom"
          help="Le nouveau nom s'affiche sur toutes les adresses de ce type."
          required
          value={label}
          onChange={setLabel}
          error={problem}
        />
        {!problem && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            Enregistrer
          </Button>
          <Button onClick={onClose}>Annuler</Button>
        </div>
      </form>
    </Dialog>
  );
}

function DeleteType({ type, onClose }: DialogProps) {
  const { api } = useTenant();
  const remove = useAddressTypeChange(() => api("DELETE", url(type)), onClose);
  return (
    <Dialog title={`Supprimer « ${type.label} » ?`} onClose={onClose}>
      <p>Aucune adresse ne l'utilise. On ne pourra pas revenir en arrière.</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          Supprimer le type
        </Button>
        <Button onClick={onClose}>Annuler</Button>
      </div>
    </Dialog>
  );
}

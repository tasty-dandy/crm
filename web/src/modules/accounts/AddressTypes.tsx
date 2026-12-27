import { useState } from "react";
import type { AddressType } from "../../api/types/AddressType.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { readOf } from "../records/kind.ts";
import { ACCOUNTS } from "./kind.ts";
import { useAddressTypeChange, useAddressTypes } from "./queries.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { isAboutNames, NameInputs } from "../../core/NameInputs.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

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
      <h2 id="address-types">{t.accounts.addressTypes}</h2>
      <p className="muted">{t.accounts.addressTypesHelp}</p>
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
      aria-label={t.common.deleteThis(named(type.labels))}
      locked={locked}
      idle={idle}
      onClick={() => setOpen({ type, deleting: true })}
    >
      {t.common.delete}
    </Button>
  );

  return (
    <>
      <ErrorNote error={reorder.error ?? change.error} />
      <ul className="stack tight">
        {active.map((type, index) => (
          <li key={type.id} className="row apart">
            <strong>{named(type.labels)}</strong>
            <span className="actions">
              <Button
                className="square"
                aria-label={t.common.moveUp(named(type.labels))}
                locked={locked}
                idle={index === 0}
                busy={reorder.isPending}
                onClick={() => move(index, -1)}
              >
                <Icon name="arrowUp" />
              </Button>
              <Button
                className="square"
                aria-label={t.common.moveDown(named(type.labels))}
                locked={locked}
                idle={index === active.length - 1}
                busy={reorder.isPending}
                onClick={() => move(index, 1)}
              >
                <Icon name="arrowDown" />
              </Button>
              <Button
                aria-label={t.common.editThis(named(type.labels))}
                locked={locked}
                onClick={() => setOpen({ type, deleting: false })}
              >
                {t.common.edit}
              </Button>
              {type.used ? (
                <Button
                  aria-label={t.common.archiveThis(named(type.labels))}
                  locked={locked}
                  idle={last}
                  busy={change.isPending}
                  onClick={() => setArchived(type, "archive")}
                >
                  {t.common.archive}
                </Button>
              ) : (
                deleteButton(type, last)
              )}
            </span>
          </li>
        ))}
      </ul>
      {last && <p className="help">{t.accounts.keepOneType}</p>}
      <AddType />
      {archived.length > 0 && (
        <>
          <h3>{t.accounts.archivedTypes}</h3>
          <p className="muted">{t.accounts.archivedTypesHelp}</p>
          <ul className="stack tight">
            {archived.map((type) => (
              <li key={type.id} className="row apart">
                <span>{named(type.labels)}</span>
                <span className="actions">
                  <Button
                    aria-label={t.common.restoreThis(named(type.labels))}
                    locked={locked}
                    busy={change.isPending}
                    onClick={() => setArchived(type, "restore")}
                  >
                    {t.common.restore}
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
  const [labels, setLabels] = useState<Labels>({});
  const locked = !tenant.is_admin;
  const add = useAddressTypeChange(
    () => api("POST", "/accounts/address-types", { labels }),
    () => setLabels({}),
  );
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!locked && !add.isPending) add.mutate(undefined);
      }}
    >
      <NameInputs
        label={t.accounts.newType}
        placeholder={t.accounts.newTypeExample}
        readOnly={locked}
        value={labels}
        onChange={setLabels}
        error={add.error}
      />
      {!isAboutNames(add.error, tenant) && <ErrorNote error={add.error} />}
      <div className="row">
        <Button type="submit" locked={locked} busy={add.isPending}>
          {t.accounts.addType}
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
  const { tenant, api } = useTenant();
  const [labels, setLabels] = useState(type.labels);
  const save = useAddressTypeChange(() => api("PUT", url(type), { labels }), onClose);
  return (
    <Dialog title={t.common.editing(named(type.labels))} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate(undefined);
        }}
      >
        <NameInputs
          help={t.accounts.typeNameHelp}
          value={labels}
          onChange={setLabels}
          error={save.error}
        />
        {!isAboutNames(save.error, tenant) && <ErrorNote error={save.error} />}
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

function DeleteType({ type, onClose }: DialogProps) {
  const { api } = useTenant();
  const remove = useAddressTypeChange(() => api("DELETE", url(type)), onClose);
  return (
    <Dialog title={t.common.deleting(named(type.labels))} onClose={onClose}>
      <p>
        {t.accounts.typeUnused} {t.common.noWayBack}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {t.accounts.deleteType}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

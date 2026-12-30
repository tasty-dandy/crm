import { useState } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { Address } from "../../api/types/Address.ts";
import type { AddressInput } from "../../api/types/AddressInput.ts";
import { useCountries, useCountryName } from "../../core/countries.ts";
import { countryOptions } from "../../core/countryList.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Dialog, ErrorNote, Opener, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { typeOptions, useTypeNames, useTypes } from "../schemas/typeLists.ts";
import { ADDRESS_TYPES } from "./kind.ts";
import { useAccountChange } from "./queries.ts";
import { reference, t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { columnNames } from "../../i18n/names.ts";

interface Props {
  account: AccountDetail;
  /** Past or archived: nothing can be done. */
  frozen: boolean;
  locked: boolean;
}

export function Addresses({ account, frozen, locked }: Props) {
  const [open, setOpen] = useState<{ address?: Address; removing?: boolean } | null>(null);
  const typeName = useTypeNames(ADDRESS_TYPES);
  const countryName = useCountryName();
  const close = () => setOpen(null);
  return (
    <section className="card stack">
      <div className="row apart">
        <h2>{columnNames("accounts", ["addresses"]).addresses}</h2>
        {!frozen && (
          <Button writes locked={locked} onClick={() => setOpen({})}>
            {t.accounts.addAddress}
          </Button>
        )}
      </div>
      {account.addresses.length === 0 ? (
        <p className="muted">{t.accounts.noAddress}</p>
      ) : (
        <ul className="stack tight">
          {account.addresses.map((address) => (
            <li key={address.id} className="row apart opens">
              <span className="identity">
                <IconTile icon="pin" color="pink" />
                <span className="lines">
                  <span className="muted">{typeName(address.kind)}</span>
                  <strong>
                    {frozen ? (
                      address.line1
                    ) : (
                      <Opener writes locked={locked} onOpen={() => setOpen({ address })}>
                        {address.line1}
                      </Opener>
                    )}
                  </strong>
                  {address.line2 && <span>{address.line2}</span>}
                  <span>
                    {address.postal_code} {address.city}
                  </span>
                  {address.country !== homeCountry() && <span>{countryName(address.country)}</span>}
                </span>
              </span>
              {!frozen && (
                <span className="actions">
                  <Button
                    aria-label={t.accounts.removeThisAddress(address.line1)}
                    locked={locked}
                    onClick={() => setOpen({ address, removing: true })}
                  >
                    {t.common.remove}
                  </Button>
                  <Icon name="right" />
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

const EMPTY = { kind: "", line1: "", line2: "", postal_code: "", city: "" };

/** The country of the tenant. */
const homeCountry = () => reference.slice(-2);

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
  const [draft, setDraft] = useState({
    ...EMPTY,
    country: homeCountry(),
    ...address,
    line2: address?.line2 ?? "",
    postal_code: address?.postal_code ?? "",
  });
  const countries = countryOptions(useCountries().data ?? [], draft.country);
  const types = typeOptions(useTypes(ADDRESS_TYPES).data ?? [], address?.kind);
  const kind = draft.kind || (types[0]?.value ?? "");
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
    <Dialog title={address ? t.accounts.editAddress : t.accounts.addAddress} onClose={onClose}>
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
          label={t.accounts.usedFor}
          value={kind}
          onChange={(value) => setDraft({ ...draft, kind: value })}
          options={types}
          error={problemOf(save.error, "kind")}
        />
        {text("line1", t.accounts.addressLine)}
        {text("line2", t.accounts.addressMore, true)}
        {text("postal_code", t.accounts.postalCode, true)}
        {text("city", t.accounts.city)}
        <Select
          label={t.accounts.country}
          value={draft.country}
          onChange={(value) => setDraft({ ...draft, country: value })}
          options={countries}
          error={problemOf(save.error, "country")}
        />
        <ErrorNote error={save.error} />
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.accounts.saveAddress}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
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
    <Dialog title={t.accounts.removingAddress} onClose={onClose}>
      <p>
        {address.line1}, {address.city}. {t.records.staysInHistory}
      </p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {t.accounts.removeAddress}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

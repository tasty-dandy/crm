import { useState } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { ExtendedAddress } from "../../api/types/ExtendedAddress.ts";
import type { AddressInput } from "../../api/types/AddressInput.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import { useCountries, useCountryName } from "../../core/countries.ts";
import { countryOptions } from "../../core/countryList.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Dialog, ErrorNote, Opener, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { typeOptions, useTypeNames, useTypes } from "../schemas/typeLists.ts";
import { AddedInputs, AddedLines, isAboutAdded } from "../records/Added.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { valuesOf } from "../schemas/values.ts";
import { ADDRESS_TYPES, ADDRESSES } from "./kind.ts";
import { useAccountChange } from "./queries.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { columnNames } from "../../i18n/names.ts";

interface Props {
  account: AccountDetail;
  /** Past or archived: nothing can be done. */
  frozen: boolean;
  locked: boolean;
  schemas: ExtendedSchema[];
}

export function Addresses({ account, frozen, locked, schemas }: Props) {
  const [open, setOpen] = useState<{ address?: ExtendedAddress; removing?: boolean } | null>(null);
  const typeName = useTypeNames(ADDRESS_TYPES);
  const countryName = useCountryName();
  const { tenant } = useTenant();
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
                  {address.country !== tenant.country && <span>{countryName(address.country)}</span>}
                  <AddedLines target={ADDRESSES} values={address.extended} schemas={schemas} />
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
        open && (
          <WithPresets target={ADDRESSES} parent={account.id}>
            {(presets) => (
              <AddressForm
                accountId={account.id}
                address={open.address}
                presets={open.address ? [] : presets}
                schemas={schemas}
                onClose={close}
              />
            )}
          </WithPresets>
        )
      )}
    </section>
  );
}

function AddressForm({
  accountId,
  address,
  presets,
  schemas,
  onClose,
}: {
  accountId: string;
  address: ExtendedAddress | undefined;
  presets: AvailablePreset[];
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const { api, tenant } = useTenant();
  const start = useStart({
    target: ADDRESSES,
    schemas,
    presets,
    usual: {
      kind: address?.kind ?? "",
      line1: address?.line1 ?? "",
      line2: address?.line2 ?? "",
      postal_code: address?.postal_code ?? "",
      city: address?.city ?? "",
      country: address?.country ?? tenant.country,
    },
    saved: address?.extended,
  });
  const { draft, set } = start;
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
      onChange={(value) => set({ [key]: value })}
      error={problemOf(save.error, key)}
    />
  );
  return (
    <Dialog title={address ? t.accounts.editAddress : t.accounts.addAddress} onClose={onClose}>
      <form
        noValidate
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
            extended: valuesOf(start.properties, start.extended, schemas),
          });
        }}
      >
        {start.choice}
        <Select
          label={t.accounts.usedFor}
          value={kind}
          onChange={(value) => set({ kind: value })}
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
          onChange={(value) => set({ country: value })}
          options={countries}
          error={problemOf(save.error, "country")}
        />
        <AddedInputs
          fields={start.properties}
          drafts={start.extended}
          onChange={start.setExtended}
          schemas={schemas}
          error={save.error}
        />
        {!isAboutAdded(save.error) && <ErrorNote error={save.error} />}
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
  address: ExtendedAddress;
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

import { useState } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { ExtendedAddress } from "../../api/types/ExtendedAddress.ts";
import type { AddressInput } from "../../api/types/AddressInput.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useCountries, useCountryName } from "../../core/countries.ts";
import { countryOptions } from "../../core/countryList.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Checkbox, Dialog, ErrorNote, Select, TextInput } from "../../ui/controls.tsx";
import { typeOptions, useTypeNames, useTypes, useWithdrawnTypes } from "../schemas/typeLists.ts";
import { ToChange } from "../schemas/Withdrawn.tsx";
import { AddedInputs, AddedLines, hasWithdrawn, isAboutAdded } from "../records/Added.tsx";
import { useRowActions } from "../records/actions.tsx";
import { Badges, type NamedRow, UseFor, useReplacements } from "../records/OnlyOne.tsx";
import { RemoveRow, RowsCard } from "../records/Rows.tsx";
import { OfRecord, RowSpecializationParts, SpecializedLines, useRowSpecializations } from "../records/specializations.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { placeOf as typedPlace, PositionInput } from "../territories/Position.tsx";
import { valuesOf } from "../schemas/values.ts";
import { useAddressCheck, useAddressService } from "./AddressCheck.tsx";
import { knows } from "./checking.ts";
import { ACCOUNTS, ADDRESS_TYPES, ADDRESSES, offFormat } from "./kind.ts";
import { useAccountChange } from "./queries.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { columnNames, named } from "../../i18n/names.ts";

interface Props {
  account: AccountDetail;
  /** Past or archived: nothing can be done. */
  frozen: boolean;
  schemas: ExtendedSchema[];
}

export function Addresses({ account, frozen, schemas }: Props) {
  const typeName = useTypeNames(ADDRESS_TYPES);
  const withdrawn = useWithdrawnTypes(ADDRESS_TYPES);
  const countryName = useCountryName();
  const { tenant, perform } = useTenant();
  const actions = useRowActions(ACCOUNTS, account.id, "address");
  const service = useAddressService();
  const isInDoubt = ({ country, is_verified }: ExtendedAddress) => !is_verified && knows(service, country);
  return (
    <RowsCard<ExtendedAddress>
      title={columnNames("accounts", ["addresses"]).addresses}
      rows={account.addresses}
      icon="pin"
      color="pink"
      texts={{
        empty: t.accounts.noAddress,
        removeThis: t.accounts.removeThisAddress,
      }}
      actions={actions}
      frozen={frozen}
      look={(address) => ({
        above: (
          <>
            {typeName(address.kind)}
            {withdrawn(address.kind) && <ToChange />}
            {address.is_primary && (
              <>
                {" "}
                <span className="chip primary">{t.accounts.isPrimary}</span>
              </>
            )}
            {isInDoubt(address) && (
              <>
                {" "}
                <span className="chip to-change">{t.accounts.checking.unverified}</span>
              </>
            )}
            {address.is_position_outdated && (
              <>
                {" "}
                <span className="chip to-change">{t.territories.position.toReview}</span>
              </>
            )}{" "}
            <Badges target={ADDRESSES} schemas={schemas} row={address} />
          </>
        ),
        name: address.line1,
        actions: (
          <UseFor
            target={ADDRESSES}
            schemas={schemas}
            row={address}
            name={address.line1}
            kind={ACCOUNTS}
            edit={actions.edit}
            save={(action, values) => {
              const { id, off_format: _, ...same } = address;
              const body: AddressInput = { ...same, ...values };
              return perform(action, "PUT", `/accounts/${account.id}/addresses/${id}`, body);
            }}
          />
        ),
        toCheck: isInDoubt(address)
          ? { label: t.accounts.checking.checkIt, name: t.accounts.checking.checkThis(address.line1) }
          : undefined,
        toChange: withdrawn(address.kind) || hasWithdrawn(ADDRESSES, address.extended, schemas),
        below: (
          <>
            {address.line2 && <span>{address.line2}</span>}
            <span>
              {address.postal_code} {address.city}
            </span>
            {address.country !== tenant.country && <span>{countryName(address.country)}</span>}
            <AddedLines target={ADDRESSES} values={address.extended} schemas={schemas} row={address.id} />
            <SpecializedLines all={address.specializations} schemas={schemas} />
          </>
        ),
      })}
      form={(action, address, close, checking) => (
        <WithPresets target={ADDRESSES} parent={account.id}>
          {(presets) => (
            <AddressForm
              action={action}
              accountId={account.id}
              address={address}
              checking={checking}
              primary={account.addresses.find((one) => one.is_primary && one.id !== address?.id)}
              presets={address ? [] : presets}
              schemas={schemas}
              onClose={close}
            />
          )}
        </WithPresets>
      )}
      removal={(action, address, close) => (
        <RemoveAddress
          action={action}
          accountId={account.id}
          address={address}
          others={account.addresses.filter(({ id }) => id !== address.id)}
          schemas={schemas}
          onClose={close}
        />
      )}
    />
  );
}

/** A form holds texts, as the presets give them. */
const TICKED = "true";

/** What a service or someone said of an address: of a new one, nothing. */
const placeOf = (address: ExtendedAddress | undefined) => ({
  is_verified: address?.is_verified ? TICKED : "",
  latitude: String(address?.latitude ?? ""),
  longitude: String(address?.longitude ?? ""),
  is_position_outdated: address?.is_position_outdated ? TICKED : "",
});

function AddressForm({
  action,
  accountId,
  address,
  checking,
  primary,
  presets,
  schemas,
  onClose,
}: {
  action: ScreenAction;
  accountId: string;
  address: ExtendedAddress | undefined;
  /** It opens to check the address. */
  checking: boolean;
  /** Another one, which is the main one so far. */
  primary: ExtendedAddress | undefined;
  presets: AvailablePreset[];
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const { perform, tenant } = useTenant();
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
      is_primary: address?.is_primary ? TICKED : "",
      ...placeOf(address),
    },
    saved: address?.extended,
    // It looks for what is typed in the address itself.
    inForm: true,
  });
  const { draft, set } = start;
  const countries = countryOptions(useCountries().data ?? [], draft.country);
  const types = typeOptions(useTypes(ADDRESS_TYPES).data ?? [], address?.kind);
  const kind = draft.kind || (types[0]?.value ?? "");
  const isVerified = draft.is_verified === TICKED;
  const place = typedPlace(draft);
  const [tried, setTried] = useState(false);
  const check = useAddressCheck({
    written: draft,
    country: draft.country,
    verified: isVerified,
    pressed: checking,
    // What is not said of this one was said of another.
    onTake: (found) => start.take({ ...found, fields: { ...placeOf(undefined), ...found.fields } }),
  });
  /** Written otherwise, it is not the one that was found any more. Where someone put it stays. */
  const rewrite = (change: Partial<Record<"line1" | "postal_code" | "city" | "country", string>>) => {
    check.typed();
    const isPlaced = address !== undefined && !isVerified && draft.latitude !== "";
    set({ ...change, ...(isVerified ? placeOf(undefined) : isPlaced && { is_position_outdated: TICKED }) });
  };
  const isWritten = address !== undefined &&
    (["line1", "postal_code", "city", "country"] as const).every((key) => draft[key] === (address[key] ?? ""));
  const input = {
    kind,
    line1: draft.line1,
    line2: draft.line2 || null,
    postal_code: draft.postal_code || null,
    city: draft.city,
    country: draft.country,
    is_primary: draft.is_primary === TICKED,
    is_verified: isVerified,
    latitude: place?.latitude ?? null,
    longitude: place?.longitude ?? null,
    is_position_outdated: draft.is_position_outdated === TICKED && place?.latitude != null,
    extended: valuesOf(start.properties, start.extended, schemas),
  };
  const specialized = useRowSpecializations({
    target: ADDRESSES,
    schemas,
    record: { ...input, id: address?.id, account_id: accountId },
    saved: address?.specializations,
  });
  const save = useAccountChange(
    async () => {
      const body: AddressInput = await specialized.sent(input);
      return address
        ? perform(action, "PUT", `/accounts/${accountId}/addresses/${address.id}`, body)
        : perform(action, "POST", `/accounts/${accountId}/addresses`, body);
    },
    onClose,
  );
  const same = draft.postal_code === address?.postal_code && draft.country === address.country;
  const off = same && address.off_format.includes("postal_code");
  const text = (key: "line1" | "line2" | "postal_code" | "city", label: string, optional = false) => (
    <TextInput
      label={label}
      optional={optional}
      required={!optional}
      value={draft[key]}
      autoComplete={key === "line1" ? "off" : undefined}
      onChange={(value) => (key === "line2" ? set({ line2: value }) : rewrite({ [key]: value }))}
      help={off && key === "postal_code" ? offFormat(key, address.country) : undefined}
      error={problemOf(save.error, key)}
    />
  );
  return (
    <Dialog title={named(action.names)} onClose={onClose}>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (save.isPending) return;
          setTried(true);
          if (place) save.mutate(undefined);
        }}
      >
        <OfRecord kind={ACCOUNTS}>
          {start.choice}
          <Select
            label={t.accounts.usedFor}
            value={kind}
            onChange={(value) => set({ kind: value })}
            options={types}
            error={problemOf(save.error, "kind")}
          />
          {/* Before the address: it tells whether something can be looked for. */}
          <Select
            label={t.accounts.country}
            value={draft.country}
            onChange={(value) => rewrite({ country: value })}
            options={countries}
            error={problemOf(save.error, "country")}
          />
          {text("line1", t.accounts.addressLine)}
          {check.suggestions}
          {text("line2", t.accounts.addressMore, true)}
          {text("postal_code", t.accounts.postalCode, true)}
          {text("city", t.accounts.city)}
          {check.result}
          <PositionInput
            typed={draft}
            country={draft.country}
            outdated={draft.is_position_outdated === TICKED}
            checked={tried}
            problems={{
              latitude: problemOf(save.error, "latitude") ?? undefined,
              longitude: problemOf(save.error, "longitude") ?? undefined,
            }}
            onChange={(typed) => set({ ...typed, is_position_outdated: "" })}
            onConfirm={isWritten ? () => set({ is_position_outdated: "" }) : undefined}
          />
          <Checkbox
            label={columnNames(ADDRESSES, ["is_primary"]).is_primary}
            checked={draft.is_primary === TICKED}
            onChange={(ticked) => set({ is_primary: ticked ? TICKED : "" })}
            help={
              primary
                ? t.accounts.replacesPrimary(`${primary.line1}, ${primary.city}`)
                : t.accounts.primaryHelp
            }
          />
          <AddedInputs
            fields={start.properties}
            drafts={start.extended}
            onChange={start.setExtended}
            schemas={schemas}
            error={save.error}
            saved={address?.extended}
            live={{ target: ADDRESSES, record: { ...input, id: address?.id }, of: accountId }}
          />
        </OfRecord>
        <RowSpecializationParts of={specialized} refused={save.error} />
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
  action,
  accountId,
  address,
  others,
  schemas,
  onClose,
}: {
  action: ScreenAction;
  accountId: string;
  address: ExtendedAddress;
  others: ExtendedAddress[];
  schemas: ExtendedSchema[];
  onClose: () => void;
}) {
  const { perform } = useTenant();
  const replacements = useReplacements({
    target: ADDRESSES,
    schemas,
    row: address,
    others: others.map((one): NamedRow => ({ ...one, name: `${one.line1}, ${one.city}` })),
  });
  const url = `/accounts/${accountId}/addresses/${address.id}`;
  const remove = useAccountChange(
    () => perform(action, "DELETE", url + replacements.query),
    onClose,
  );
  return (
    <RemoveRow
      title={t.accounts.removingAddress}
      confirm={named(action.names)}
      remove={{ ...remove, mutate: () => remove.mutate(undefined) }}
      replacements={replacements}
      onClose={onClose}
    >
      {address.line1}, {address.city}
    </RemoveRow>
  );
}

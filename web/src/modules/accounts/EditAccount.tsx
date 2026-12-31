import type { Account } from "../../api/types/Account.ts";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import { useCountryName } from "../../core/countries.ts";
import { Select } from "../../ui/controls.tsx";
import { EditRecord, type FormTools } from "../records/EditRecord.tsx";
import { type Choice, Picker } from "../records/Picker.tsx";
import { useMemberNames, useOwnerOptions } from "../records/owner.tsx";
import { ownWords } from "./changes.ts";
import { CountrySelect } from "./CountrySelect.tsx";
import { isHidden } from "./ParentLink.tsx";
import { useIndustries, useIndustryNames } from "./industries.ts";
import { keyOptions } from "../schemas/valueTree.ts";
import { type AccountField, ACCOUNTS, offFormat, statusOptions } from "./kind.ts";
import { useAccount } from "./queries.ts";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";

export function EditAccount() {
  const member = useMemberNames();
  const industry = useIndustryNames().full;
  const country = useCountryName();
  return (
    <EditRecord<AccountField, AccountDetail>
      kind={ACCOUNTS}
      nameOf={(account) => account.name}
      own={ownWords({ member, industry, country })}
    >
      {(form) => <Fields {...form} />}
    </EditRecord>
  );
}

function Fields({ base, draft, set, text, problem }: FormTools<AccountField, AccountDetail>) {
  const owners = useOwnerOptions(ACCOUNTS, base.assigned_user_id);
  const industries = useIndustries().data;
  const { labels } = ACCOUNTS;
  const number = (key: "registration_number" | "vat_number") => {
    const same = draft[key] === base[key] && draft.country === base.country;
    const off = same && base.off_format.includes(key);
    return text(key, off ? offFormat(key, base.country) : undefined);
  };
  return (
    <>
      {text("name")}
      <Select
        label={labels.status}
        value={draft.status}
        onChange={(status) => set("status", status)}
        options={statusOptions()}
      />
      <Select
        label={labels.assigned_user_id}
        value={draft.assigned_user_id}
        onChange={(owner) => set("assigned_user_id", owner)}
        options={owners}
        error={problem("assigned_user_id")}
      />
      <Select
        label={labels.industry}
        value={draft.industry}
        onChange={(industry) => set("industry", industry)}
        options={[
          { value: "", label: t.accounts.noIndustry },
          ...keyOptions(industries ?? [], base.industry),
        ]}
        help={industries?.length === 0 ? t.accounts.industries.noneYet : undefined}
        error={problem("industry")}
      />
      {text("website")}
      <CountrySelect
        value={draft.country}
        onChange={(country) => set("country", country)}
        error={problem("country")}
      />
      {number("registration_number")}
      {number("vat_number")}
      <ParentPicker
        account={base.id}
        value={draft.parent_id}
        onChange={(parent) => set("parent_id", parent)}
        error={problem("parent_id")}
      />
    </>
  );
}

/** Finds the account that this one is under. */
function ParentPicker({
  account,
  value,
  onChange,
  error,
}: {
  account: string;
  value: string;
  onChange: (id: string) => void;
  error: string | null;
}) {
  const industry = useIndustryNames().full;
  const parent = useAccount(value);
  const choiceOf = ({ id, name, industry: key }: Account): Choice => ({
    id,
    name,
    note: key && industry(key),
  });
  const chosen = (): Choice => {
    if (parent.data) return choiceOf(parent.data);
    return { id: value, name: isHidden(parent.error) ? t.accounts.hiddenParent : t.links.reading };
  };
  return (
    <Picker<Account>
      kind={ACCOUNTS}
      label={ACCOUNTS.labels.parent_id}
      optional
      search={t.links.search(tableName(ACCOUNTS.name))}
      noMatch={t.links.noMatch}
      except={account}
      choiceOf={choiceOf}
      value={value ? chosen() : null}
      onChange={(choice) => onChange(choice?.id ?? "")}
      error={error}
    />
  );
}

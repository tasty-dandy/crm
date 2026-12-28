import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import { Select } from "../../ui/controls.tsx";
import { EditRecord, type FormTools } from "../records/EditRecord.tsx";
import { ownWords } from "./changes.ts";
import { GroupLink } from "./GroupLink.tsx";
import { useIndustries, useIndustryNames } from "./industries.ts";
import { industryOptions } from "./industryTree.ts";
import { type AccountField, ACCOUNTS, statusOptions } from "./kind.ts";
import { useMemberNames, useOwnerOptions } from "./queries.ts";
import { t } from "../../i18n/index.ts";

export function EditAccount() {
  const member = useMemberNames();
  const industry = useIndustryNames().full;
  return (
    <EditRecord<AccountField, AccountDetail>
      kind={ACCOUNTS}
      nameOf={(account) => account.name}
      own={ownWords({ member, industry })}
    >
      {(form) => <Fields {...form} />}
    </EditRecord>
  );
}

function Fields({ base, draft, set, text, problem }: FormTools<AccountField, AccountDetail>) {
  const owners = useOwnerOptions(base.assigned_user_id);
  const industries = useIndustries().data;
  const { labels } = ACCOUNTS;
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
        label={labels.industry_id}
        value={draft.industry_id}
        onChange={(industry) => set("industry_id", industry)}
        options={[
          { value: "", label: t.accounts.noIndustry },
          ...industryOptions(industries ?? [], base.industry_id),
        ]}
        help={industries?.length === 0 ? t.accounts.industries.noneYet : undefined}
        error={problem("industry_id")}
      />
      {text("website")}
      {text("registration_number")}
      {text("vat_number")}
      {base.parent_id && (
        <p>
          {labels.parent_id}
          {t.common.colon}
          <GroupLink id={base.parent_id} />
        </p>
      )}
    </>
  );
}

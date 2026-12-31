import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import { Select } from "../../ui/controls.tsx";
import { EditRecord, type FormTools } from "../records/EditRecord.tsx";
import { useMemberNames, useOwnerOptions } from "../records/owner.tsx";
import { ownWords } from "./changes.ts";
import { GroupLink } from "./GroupLink.tsx";
import { IndustryInput } from "./IndustryInput.tsx";
import { useIndustryNames, useWithdrawnIndustry } from "./industries.ts";
import { type AccountField, ACCOUNTS, statusOptions } from "./kind.ts";
import { t } from "../../i18n/index.ts";

export function EditAccount() {
  const member = useMemberNames();
  const industry = useIndustryNames().full;
  const withdrawn = useWithdrawnIndustry();
  return (
    <EditRecord<AccountField, AccountDetail>
      kind={ACCOUNTS}
      nameOf={(account) => account.name}
      own={ownWords({ member, industry })}
      toChange={({ industry }) =>
        industry && withdrawn(industry) ? [ACCOUNTS.labels.industry] : []
      }
    >
      {(form) => <Fields {...form} />}
    </EditRecord>
  );
}

function Fields({ base, draft, set, text, problem }: FormTools<AccountField, AccountDetail>) {
  const owners = useOwnerOptions(ACCOUNTS, base.assigned_user_id);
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
      <IndustryInput
        value={draft.industry}
        current={base.industry}
        onChange={(industry) => set("industry", industry)}
        error={problem("industry")}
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

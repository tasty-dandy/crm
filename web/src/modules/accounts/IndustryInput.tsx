import { t } from "../../i18n/index.ts";
import { Select } from "../../ui/controls.tsx";
import { keyOptions } from "../schemas/valueTree.ts";
import { useIndustries } from "./industries.ts";
import { ACCOUNTS } from "./kind.ts";

/** To choose the industry of an account. `current`: what it has now, even withdrawn. */
export function IndustryInput({
  value,
  current,
  onChange,
  error,
}: {
  value: string;
  current: string | null;
  onChange: (industry: string) => void;
  error: string | null;
}) {
  const industries = useIndustries().data;
  return (
    <Select
      label={ACCOUNTS.labels.industry}
      value={value}
      onChange={onChange}
      options={[
        { value: "", label: t.accounts.noIndustry },
        ...keyOptions(industries ?? [], current),
      ]}
      help={industries?.length === 0 ? t.accounts.industries.noneYet : undefined}
      error={error}
    />
  );
}

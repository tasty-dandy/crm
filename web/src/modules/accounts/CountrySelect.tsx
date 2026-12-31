import { useCountries } from "../../core/countries.ts";
import { countryOptions } from "../../core/countryList.ts";
import { t } from "../../i18n/index.ts";
import { Select } from "../../ui/controls.tsx";
import { ACCOUNTS } from "./kind.ts";

/** The country of an account, which tells how its numbers are written. */
export function CountrySelect({
  value,
  onChange,
  help,
  error,
}: {
  value: string;
  onChange: (country: string) => void;
  help?: string;
  error: string | null;
}) {
  const countries = countryOptions(useCountries().data ?? [], value);
  return (
    <Select
      label={ACCOUNTS.labels.country}
      optional
      value={value}
      onChange={onChange}
      options={[
        { value: "", label: t.common.notFilled },
        ...countries.filter((country) => country.value),
      ]}
      help={value ? help : t.accounts.withoutCountry}
      error={error}
    />
  );
}

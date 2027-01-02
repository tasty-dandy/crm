import { t } from "../i18n/index.ts";
import { capital } from "../i18n/words.ts";
import { Checkbox } from "../ui/controls.tsx";
import { ACTIONS, nameIn, type Rights } from "./roles.ts";

interface Box {
  checked: boolean;
  onChange: (given: boolean) => void;
}

/** What can be done with each type of record. */
export function RightsTable({
  heading,
  records,
  box,
  missing,
}: {
  heading: string;
  records: Rights["records"];
  /** `null` for a permission that cannot be chosen. */
  box: (permission: string) => Box | null;
  /** Why it cannot be. */
  missing?: string;
}) {
  return (
    <table className="rights">
      <thead>
        <tr>
          <th scope="col">{heading}</th>
          {ACTIONS.map((action) => (
            <th key={action} scope="col">
              {capital(t.roles[action])}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {records.map((record) => (
          <tr key={record.grants.read} className={record.of && "within"}>
            <th scope="row">{record.name}</th>
            {ACTIONS.map((action) => {
              const permission = record.grants[action];
              const given = permission ? box(permission) : null;
              return (
                <td key={action}>
                  {given ? (
                    <Checkbox
                      {...given}
                      label={
                        <span className="visually-hidden">
                          {nameIn(record) + t.common.colon + t.roles[action]}
                        </span>
                      }
                    />
                  ) : (
                    (permission || record.of) && (
                      <>
                        <span aria-hidden="true" className="muted">
                          –
                        </span>
                        <span className="visually-hidden">{permission ? missing : t.roles.asRecord}</span>
                      </>
                    )
                  )}
                </td>
              );
            })}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

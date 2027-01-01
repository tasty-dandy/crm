import type { ReactNode } from "react";
import { Link, NavLink } from "react-router";
import type { Customer } from "../api/types/Customer.ts";
import type { Profile } from "../api/types/Profile.ts";
import { t } from "../i18n/index.ts";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { MainMenu } from "./MainMenu.tsx";
import { adminsPath, customerPath } from "./customers.ts";
import { BackupCodeUsed, MySignInLink } from "./MySignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";

const Initial = ({ name }: { name: string }) => (
  <span aria-hidden="true" className="tile round small ink">
    {name.charAt(0).toUpperCase()}
  </span>
);

/** Goes from one customer account to another, when the person has several. */
function CustomerChoice({ customer, customers }: { customer: Customer; customers: Customer[] }) {
  const others = customers.filter(({ id }) => id !== customer.id);
  if (others.length === 0) {
    return (
      <div className="tenant">
        <Initial name={customer.name} />
        <span className="grow">{customer.name}</span>
      </div>
    );
  }
  return (
    // Closed again once in the other one.
    <details key={customer.id} className="switch">
      <summary className="tenant" aria-label={t.customers.change(customer.name)}>
        <Initial name={customer.name} />
        <span className="grow">{customer.name}</span>
        <Icon name="down" />
      </summary>
      <ul className="menu">
        {others.map(({ id, name }) => (
          <li key={id}>
            <Link to={customerPath(id)}>
              <Initial name={name} />
              {name}
            </Link>
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Around the pages of a customer account. */
export function CustomerShell({
  profile: { user, customers, administers_crm },
  customer,
  onTenants = false,
  children,
}: {
  profile: Profile;
  customer: Customer;
  /** Its first page has several addresses. */
  onTenants?: boolean;
  children: ReactNode;
}) {
  return (
    <div className="shell">
      <MainMenu label={t.core.mainMenu}>
        <CustomerChoice customer={customer} customers={customers ?? []} />
        <div className="menu">
          <Link to={customerPath(customer.id)} aria-current={onTenants ? "page" : undefined}>
            <IconTile icon="building" color="purple" />
            {t.core.myTenants}
          </Link>
          <NavLink to={adminsPath(customer.id)}>
            <IconTile icon="person" color="blue" />
            {t.customers.admins.title}
          </NavLink>
          {administers_crm && (
            <Link to="/administration">
              <IconTile icon="gear" color="teal" />
              {t.core.administerCrm}
            </Link>
          )}
        </div>
        <div className="person">
          <Avatar name={user.name} size="medium" />
          <span className="lines">
            <strong>{user.name}</strong>
            <MySignInLink />
            <SignOutButton />
          </span>
        </div>
      </MainMenu>
      <main>
        <div className="stack edit">
          <BackupCodeUsed />
          {children}
        </div>
      </main>
    </div>
  );
}

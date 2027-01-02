import type { ReactNode } from "react";
import { Skyline } from "../ui/art.tsx";
import { LegalLinks } from "./legal.tsx";

/** Frame of the pages seen before entering a tenant. */
export function Entrance({
  title,
  intro,
  children,
}: {
  title: string;
  intro: string;
  children: ReactNode;
}) {
  return (
    <div className="entrance">
      <header>
        <span className="brand">CRM</span>
        <Skyline onBlue />
        <div>
          <h1>{title}</h1>
          <p>{intro}</p>
        </div>
      </header>
      <main>
        {children}
        <LegalLinks />
      </main>
    </div>
  );
}

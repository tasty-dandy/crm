/** What a person sees when an agent asks to work for them. */
import type { Texts } from "../index.ts";

const agents: Texts["agents"] = {
  title: "Einen Agenten zulassen",
  intro: "Er arbeitet für Sie, innerhalb der Grenzen, die Sie wählen.",
  asks: (agent, tenant) => `${agent} bittet um Zugriff auf ${tenant}`,
  asksAny: (agent) => `${agent} bittet um Zugriff auf das CRM`,
  you: (name) => `Ihr Konto: ${name}.`,
  notYou: "Das sind nicht Sie?",
  returnsTo: "Er kehrt zurück zur Adresse",
  ownName: (agent) => `„${agent}“ ist der Name, den er sich selbst gibt: Prüfen Sie diese Adresse.`,
  tenant: "Unternehmen",
  choose: "Wählen Sie",
  production: (name) => `${name} (Produktion)`,
  copyOf: (name, production) => `${name} (Kopie von ${production})`,
  newProfile: "Neues Profil",
  can: (agent) => `${agent} wird Folgendes können:`,
  sight: "Er sieht nur die Datensätze, die Sie sehen.",
  kept: "Dieses Profil wird in Ihrem Bereich gespeichert und ist wiederverwendbar.",
  allow: "Zulassen",
  saveAndAllow: "Speichern und zulassen",
  refuse: "Ablehnen",
  notAllowed: (tenant) => `Mit Ihrer Rolle können Sie keinen Agenten mit ${tenant} verbinden. Fragen Sie einen Administrator.`,
  notAllowedAnywhere: "In keinem Ihrer Unternehmen können Sie einen Agenten verbinden. Fragen Sie einen Administrator.",
  goBack: (agent) => `Zurück zu ${agent}`,
  address: "Adresse für einen Agenten wie Claude",
  suspended: "Mit Ihrer Rolle können Sie keinen Agenten mehr verbinden. Ihre Agenten sind ausgesetzt und funktionieren wieder, sobald Sie dieses Recht zurückerhalten.",
  cutHelp: "Seine Aufrufe werden sofort abgelehnt. Eine getrennte Verbindung lässt sich nicht wiederherstellen: Sie müssen den Agenten erneut verbinden.",
};

export default agents;

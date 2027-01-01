/** What a person sees when an agent asks to work for them. */
import type { Texts } from "../index.ts";

const agents: Texts["agents"] = {
  title: "Authorize an agent",
  intro: "It will work for you, within the limit that you choose.",
  asks: (agent, tenant) => `${agent} asks for access to ${tenant}`,
  asksAny: (agent) => `${agent} asks for access to the CRM`,
  you: (name) => `Your account: ${name}.`,
  notYou: "Not you?",
  returnsTo: "It will go back to the address",
  ownName: (agent) => `“${agent}” is the name it gives itself: check this address.`,
  tenant: "Company",
  choose: "Choose",
  production: (name) => `${name} (production)`,
  copyOf: (name, production) => `${name} (copy of ${production})`,
  newProfile: "New profile",
  can: (agent) => `${agent} will be able to:`,
  sight: "It will only see the records that you see.",
  kept: "This profile will be saved in your space, and can be used again.",
  allow: "Authorize",
  saveAndAllow: "Save and authorize",
  refuse: "Refuse",
  notAllowed: (tenant) => `Your role does not let you connect an agent to ${tenant}. Ask an administrator.`,
  notAllowedAnywhere: "None of your companies lets you connect an agent. Ask an administrator.",
  goBack: (agent) => `Go back to ${agent}`,
  address: "Address to give to an agent, such as Claude",
  suspended: "Your role no longer lets you connect an agent. Your agents are suspended, and will work again if this permission is given back to you.",
  cutHelp: "Its calls will be refused at once. A connection that is cut off cannot be restored: you will have to connect the agent again.",
};

export default agents;

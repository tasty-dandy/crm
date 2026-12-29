import type { Texts } from "../index.ts";

const environments: Texts["environments"] = {
  title: "Environments",
  production: "Production",
  productionHelp: (connection) => `Where your team works. Connection: ${connection}.`,
  noVersion: "No version",
  version: (number: number, name: string) => `v${number} · ${name}`,
  firstVersion: "First settings",
  waiting: "Waiting to be sent to the git repository",
  why: "Keep every version of your settings",
  whyHelp: "Link a git repository: the CRM will keep the versions of your settings there. One is needed to try settings separately, without touching production.",
  neverRecords: "Your accounts and contacts never go there.",
  link: "Link a git repository",
  editing: "Change the git repository",
  formHelp: "Create an empty private repository at GitHub, GitLab or another service, then an access key that can write to it.",
  url: "Repository address",
  urlExample: "Example: https://github.com/norelia/crm-settings",
  key: "Access key",
  keyHelp: "It will never be shown again.",
  keyKept: "Leave empty to keep the one already saved.",
  username: "User name",
  usernameHelp: "Only if your service asks for one with the key.",
  checkAndLink: "Check and link",
  checkAndSave: "Check and save",
  repository: "Git repository",
  checkedOn: (when) => `Checked: ${when}.`,
  check: "Check",
  broken: "The git repository no longer answers as expected",
  workGoesOn: "Your team can go on working.",
};

export default environments;

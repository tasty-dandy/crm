/** Registries where modules take services written in Rust. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const registries: Texts["registries"] = {
  title: "Registries",
  intro:
    "The modules of all the companies can take services in Rust from there. Nothing comes from anywhere else.",
  add: "Allow a registry",
  none: "No registry allowed",
  noneHelp:
    "A registry is where developers publish their services in Rust. Allow one so that modules can use them.",
  address: "Address",
  access: "Access",
  usedBy: "Used by",
  public: "Public",
  keyKept: "Key saved",
  withKey: "With a key",
  services: (count) =>
    count === 0 ? "No service" : plural(count, "service", "services"),
  silent: (count) =>
    plural(
      count,
      "company does not answer: its services are not counted.",
      "companies do not answer: their services are not counted.",
    ),
  nameHelp: "Companies will see this name.",
  addressHelp:
    "Such as ghcr.io/example. It can stop at an account or a folder: nothing else will be accepted.",
  username: "Access name",
  key: "Key",
  keyHelp: "A key that can only read is enough. It is encrypted and will never be shown again.",
  keyStays: "Leave empty to keep the one that is saved.",
  test: "Try",
  answers: "The registry answers.",
  accepts: "The registry answers and accepts the key.",
  remove: "Remove",
  removing: (name) => `Remove “${name}”?`,
  removingHelp: "No module will be able to take a service from it any more.",
  removeThis: "Remove the registry",
  inUse: "Services come from this registry: it cannot be removed.",
  changes: "What was done",
  added: "Allowed",
  changed: (what) => `Changed: ${what}`,
  removed: "Removed",
  parts: { name: "name", address: "address", access: "access" },
  by: (name, when) => (name ? `by ${name}, ${when}` : when),
};

export default registries;

/** Registries where modules take services written in Rust. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const registries: Texts["registries"] = {
  title: "Registries",
  intro:
    "Die Module aller Unternehmen können von dort Dienste in Rust übernehmen. Von anderswo kommt nichts.",
  add: "Registry zulassen",
  none: "Keine Registry zugelassen",
  noneHelp:
    "Eine Registry ist der Ort, an dem Entwickler ihre Dienste in Rust veröffentlichen. Lassen Sie eine zu, damit die Module sie nutzen können.",
  address: "Adresse",
  access: "Zugang",
  usedBy: "Genutzt von",
  public: "Öffentlich",
  keyKept: "Schlüssel gespeichert",
  withKey: "Mit einem Schlüssel",
  services: (count) =>
    count === 0 ? "Kein Dienst" : plural(count, "Dienst", "Dienste"),
  silent: (count) =>
    plural(
      count,
      "Unternehmen antwortet nicht: Seine Dienste sind nicht mitgezählt.",
      "Unternehmen antworten nicht: Ihre Dienste sind nicht mitgezählt.",
    ),
  nameHelp: "Diesen Namen sehen die Unternehmen.",
  addressHelp:
    "Zum Beispiel ghcr.io/beispiel. Sie kann bei einem Konto oder einem Ordner enden: Anderes wird nicht angenommen.",
  username: "Zugangsname",
  key: "Schlüssel",
  keyHelp:
    "Ein Schlüssel, der nur lesen darf, genügt. Er wird verschlüsselt und nie wieder angezeigt.",
  keyStays: "Leer lassen, um den gespeicherten zu behalten.",
  test: "Ausprobieren",
  answers: "Die Registry antwortet.",
  accepts: "Die Registry antwortet und nimmt den Schlüssel an.",
  remove: "Entfernen",
  removing: (name) => `„${name}“ entfernen?`,
  removingHelp: "Kein Modul kann dann noch einen Dienst von dort übernehmen.",
  removeThis: "Registry entfernen",
  inUse: "Dienste kommen aus dieser Registry: Sie kann nicht entfernt werden.",
  changes: "Was getan wurde",
  added: "Zugelassen",
  changed: (what) => `Geändert: ${what}`,
  removed: "Entfernt",
  parts: { name: "Name", address: "Adresse", access: "Zugang" },
  by: (name, when) => (name ? `von ${name}, ${when}` : when),
};

export default registries;

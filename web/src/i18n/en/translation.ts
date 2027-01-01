/** The names proposed in other languages, for the whole CRM. */
import type { Texts } from "../index.ts";

const translation: Texts["translation"] = {
  title: "Translation",
  intro: "When someone creates a module, an object, a field or a page, the CRM proposes its name in English and in the other languages of the company. DeepL translates it.",
  sent: "Only these names go to DeepL, never the content of records.",
  off: "No key: these names are typed by hand.",
  on: "Translation is on.",
  since: (when) => `Key given: ${when}`,
  used: (used, limit) => `${used} characters used out of ${limit} for this period.`,
  full: "The DeepL quota is used up: until the next period, names are typed by hand.",
  failing: "Translation is not working right now.",
  key: "DeepL key",
  newKey: "New DeepL key",
  keyHelp: "In your DeepL account, on the “API Keys” page. The CRM tries it, encrypts it, then never shows it again.",
  save: "Save the key",
  saved: "Key saved.",
  remove: "Remove the key",
  removeTitle: "Remove the DeepL key?",
  removeHelp: "These names will be typed by hand, in all companies.",
};
export default translation;

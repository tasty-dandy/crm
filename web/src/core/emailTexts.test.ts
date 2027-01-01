import { expect, test } from "vitest";
import { kept, same, shown } from "./emailTexts.ts";

const names = { company: "Société", inviter: "Qui invite", link_end: "Fin du lien" };
const draft = {
  subject: "{inviter} vous invite chez {company}",
  body: "Bonjour {prénom},\n\nAvant le {link_end}. {company}",
  button: "Entrer",
};

test("variables have a name on the screen, and a key on the server", () => {
  const onScreen = shown(draft, names);
  expect(onScreen.subject).toBe("{Qui invite} vous invite chez {Société}");
  expect(onScreen.body).toBe("Bonjour {prénom},\n\nAvant le {Fin du lien}. {Société}");
  expect(same(kept(onScreen, names), draft)).toBe(true);
});

test("names that look like keys are not mixed up", () => {
  const crossed = { company: "inviter", inviter: "company", link_end: "x" };
  expect(shown(draft, crossed).subject).toBe("{company} vous invite chez {inviter}");
  expect(kept(shown(draft, crossed), crossed)).toEqual(draft);
});

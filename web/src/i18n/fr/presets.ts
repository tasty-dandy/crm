/** Values to start with, that the profiles give to people. */
import { list } from "../../ui/format.ts";
import { number, plural } from "../words.ts";

export default {
  title: "Presets",
  one: "Preset",
  intro: "Un preset remplit d'avance des champs quand on crée quelque chose. Un profil dit ensuite qui peut s'en servir.",
  create: "Nouveau preset",
  name: "Nom du preset",
  example: "Exemple : France",
  none: "Aucun preset",
  toEdit: "Pour modifier les presets",
  object: "S'applique à",
  objectFixed: "Ne change plus une fois le preset créé.",
  objectHelp: "Vous choisirez ensuite les champs à remplir.",
  fields: "Champs pré-remplis",
  fieldsHelp: "Ajoutez un champ, puis dites comment le remplir.",
  noFields: "Aucun champ pour l'instant.",
  addField: "Ajouter un champ",
  /** How a field is filled. */
  mode: "Remplissage",
  modes: { constant: "Constante", copy: "Copie depuis une source" },
  source: "Source",
  value: "Valeur",
  profiles: (count: number) => (count ? plural(count, "profil", "profils") : "Aucun profil"),
  deletion: (count: number) =>
    count === 0
      ? "Aucun profil ne l'utilise."
      : count === 1
        ? "Un profil l'utilise et ne le proposera plus."
        : `${number(count)} profils l'utilisent et ne le proposeront plus.`,
  imports: (count: number) => plural(count, "import", "imports"),
  /** The imports that have it. */
  deletionFor: (imports: string[]) =>
    imports.length === 1
      ? `Un import l'utilise et attendra un autre choix : ${imports[0]}.`
      : `${number(imports.length)} imports l'utilisent et attendront un autre choix : ${list(imports)}.`,
  /** In a profile. */
  ofProfile: "Cochez ceux que ces personnes peuvent choisir quand elles créent quelque chose.",
  noneYet: "Il n'y a pas encore de preset.",
  build: "Construire un preset",
  byDefault: "Appliqué par défaut",
  without: "Aucun preset",
  gone: "Preset supprimé",
  /** Where something is created. */
  chooseHelp: "En changer garde ce que vous avez saisi.",
};

# Grille de propriétés

Montre et règle les propriétés de ce qui est sélectionné. Provisoire ici : elle sortira
du CRM pour devenir un composant à part. Elle ne connaît donc rien du CRM, et n'a besoin
que de React.

## S'en servir

```tsx
import { PropertyGrid } from "../property-grid/index.ts";

<PropertyGrid
  subject={field.id}
  kind="Champ ajouté par Norélia"
  title="Effectif"
  groups={[{ key: "general", label: "Général" }]}
  properties={[
    { key: "name", label: "Nom", type: "text", group: "general", required: true },
    { key: "key", label: "Clé", type: "text", group: "general", readOnly: true },
  ]}
  values={values}
  onChange={(key, value) => setValues({ ...values, [key]: value })}
  errors={{ name: "Ce nom est déjà pris." }}
  onSubmit={save}
  footer={<button type="submit">Enregistrer</button>}
  texts={{ yes: "Oui", no: "Non", choose: "Choisir", required: "Obligatoire" }}
  locale="fr"
/>;
```

- L'écran garde les valeurs, donne tous les textes déjà traduits, et vérifie ce qui est saisi.
- Types : `text`, `number`, `date`, `boolean`, `choice`, `segmented` (tous les choix côte à
  côte), `check` (une case à cocher sur sa propre ligne, avec un `detail` sous son nom) et
  `custom`, dont l'écran dessine lui-même la saisie.
- `required` met un point à côté du nom : vif tant que rien n'est saisi, pâle ensuite. Une liste
  qui a déjà son choix n'en a pas. Pour `custom`, l'écran dit si c'est rempli : `needs: { filled }`.
  Hors de la grille, le même point est `RequiredMark`.
- Un texte peut avoir plusieurs lignes (`multiline`) ou s'écrire en chasse fixe (`code`), et
  `status` dit sous une valeur ce que l'écran en a trouvé. Une `action` propose, sous l'aide,
  d'aller régler ce qui manque. Les choix d'une liste déroulante se
  rangent sous des titres (`group`).
- Un groupe peut contenir des lignes à ouvrir (`rows`), comme les valeurs d'une liste, avec de
  quoi en ajouter (`add`), dire à quoi il sert (`help`), et dire sous ses valeurs ce
  qu'elles entraînent (`note`).
- `actions` se place à droite du titre, `footer` en bas, toujours en vue.
- Couleurs et polices : variables `--pg-…`, en haut de `property-grid.css`, à poser sur un
  élément qui contient la grille.

## La sortir du CRM

1. Déplacer ce dossier dans son paquet. `isolation.test.ts` ne sert que dans le CRM.
2. Dans le CRM, remplacer les imports de `property-grid/index.ts` par le nom du paquet.

`isolation.test.ts` refuse tout ce qui rendrait ces deux étapes insuffisantes : un import
du CRM ici, ou un écran qui importe autre chose que `index.ts`.

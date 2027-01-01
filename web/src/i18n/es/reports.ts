import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";
import pages from "./pages.ts";

const reports: Texts["reports"] = {
  title: "Informes",
  customize: "Personalizar",
  create: "Crear un informe",
  createHelp:
    "Un informe muestra las fichas que cumplen un guard, con las columnas que usted elija.",
  none: "Ningún informe por ahora",
  noneHelp: "Un administrador los crea para toda la empresa.",
  noneForYou: "No se le propone ningún informe: tratan de fichas a las que no tiene acceso.",
  unknown: "Este informe no existe, o no tiene acceso a él.",
  guard: (guard) => `Guard: ${guard}`,
  all: "Sin guard: todas las fichas",
  allowed: "que tiene derecho a ver",
  empty: "Ninguna ficha que mostrar",
  emptyHelp: "Ninguna ficha que tenga derecho a ver cumple este guard:",
  emptyAll: "Todavía no tiene derecho a ver ninguna de estas fichas, o no hay ninguna.",
  sortBy: (column) => `Ordenar por «${column}»`,
  seenBy: "Todo el mundo. Un informe solo se propone a quienes tienen derecho a ver sus fichas.",

  arrange: {
    ...pages.arrange,
    asItCame: "Todavía no se ha colocado ningún informe.",
    noLongerAsItCame: "Se han colocado informes.",
    emptySection: "Añada un informe con «+»: cada tabla colocada aquí es uno.",
    noneSet: "Todavía no hay ninguna tabla que vaya aquí. Cree una con «Nuevo widget».",
    refused: "No son tablas",
    refusals: {
      ...arrange.refusals,
      report: "Un informe es una tabla. Cambie su forma a «Tabla».",
    },
  },
};
export default reports;

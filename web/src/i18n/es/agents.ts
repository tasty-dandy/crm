/** What a person sees when an agent asks to work for them. */
import type { Texts } from "../index.ts";

const agents: Texts["agents"] = {
  title: "Autorizar un agente",
  intro: "Trabajará en su lugar, dentro del límite que usted elija.",
  asks: (agent, tenant) => `${agent} pide acceso a ${tenant}`,
  asksAny: (agent) => `${agent} pide acceso al CRM`,
  you: (name) => `Su cuenta: ${name}.`,
  notYou: "¿No es usted?",
  returnsTo: "Volverá a la dirección",
  ownName: (agent) => `«${agent}» es el nombre que se da a sí mismo: compruebe esta dirección.`,
  tenant: "Empresa",
  choose: "Elija",
  production: (name) => `${name} (producción)`,
  copyOf: (name, production) => `${name} (copia de ${production})`,
  newProfile: "Nuevo perfil",
  can: (agent) => `${agent} podrá:`,
  sight: "Solo verá las fichas que usted ve.",
  kept: "Este perfil se guardará en su espacio, y podrá reutilizarse.",
  allow: "Autorizar",
  saveAndAllow: "Guardar y autorizar",
  refuse: "Rechazar",
  notAllowed: (tenant) => `Su rol no permite conectar un agente a ${tenant}. Consulte a un administrador.`,
  notAllowedAnywhere: "Ninguna de sus empresas le permite conectar un agente. Consulte a un administrador.",
  goBack: (agent) => `Volver a ${agent}`,
  address: "Dirección para un agente, como Claude",
  suspended: "Su rol ya no le permite conectar un agente. Sus agentes están suspendidos, y volverán a funcionar si se le devuelve este permiso.",
  cutHelp: "Sus llamadas se rechazarán de inmediato. Una conexión cortada no se restablece: habrá que conectar el agente de nuevo.",
};

export default agents;

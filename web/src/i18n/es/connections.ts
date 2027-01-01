/** The programs that work for the members of a company, for whoever manages them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const connections: Texts["connections"] = {
  title: "Conexiones API",
  search: "Buscar un nombre o una persona",
  anyKind: "Todos los tipos",
  filters: { active: "Activas", suspended: "Suspendidas", ended: "Terminadas", cut: "Cortadas", all: "Todos los estados" },
  owner: "Propietario",
  count: (count) =>
    count === 1 ? "1 conexión" : `${count} conexiones`,
  none: "Ninguna conexión",
  noneHelp: (agent, key) =>
    `Los agentes y las claves de API de sus miembros aparecerán aquí. Para autorizar a alguien a crearlos, marque ${agent} o ${key} en su rol.`,
  openRoles: "Abrir los roles",
  noMatch: "Ninguna conexión coincide",
  noMatchHelp: "Busque otra cosa, o mire también las que ya no funcionan.",
  seeAll: "Ver todas las conexiones",
  all: "Todas las conexiones",
  gone: "Esta conexión no existe",
  made: {
    key: (owner, day) =>
      `Clave de API de ${owner}, creada el ${day}.`,
    agent: (owner, day) =>
      `Agente de ${owner}, autorizado el ${day}.`,
  },
  may: "Lo que puede hacer",
  wouldDo: "Lo que podrá hacer",
  over: "Ya nada: no funciona.",
  suspended: (owner) =>
    `El rol de ${owner} ya no permite este tipo de conexión. Está suspendida, y volverá a funcionar si se le devuelve este permiso.`,
  limited: (owner) =>
    `Es su perfil de acceso, limitado por los permisos actuales de ${owner}. Solo su propietario modifica este perfil, en su espacio.`,
  cutHelp: (owner) =>
    `Esta conexión pertenece a ${owner}. Sus llamadas se rechazarán de inmediato, y no se restablece.`,
  cutOn: (day, name) =>
    name ? `Cortada el ${day} por ${name}.` : `Cortada el ${day}.`,
  cutBy: (name) =>
    `por ${name}`,
  toOpen: "Para gestionar las conexiones API",
  blocked: "Límite alcanzado",
  limit: "Límite de llamadas",
  perMinute: "Llamadas por minuto, para cada conexión",
  limitHelp: (most) =>
    `Por encima, las llamadas se rechazan hasta el minuto siguiente. ${most} como máximo. Se aplica de inmediato, sin pasar por un lote.`,
  limitSaved: "Límite guardado.",
  refused: (count, time) =>
    count === 1
      ? `El límite se ha superado hoy: 1 llamada rechazada, a las ${time}.`
      : `El límite se ha superado hoy: ${number(count)} llamadas rechazadas, la última a las ${time}.`,
};

export default connections;

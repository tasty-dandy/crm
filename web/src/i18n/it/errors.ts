import type { Labels } from "../../api/types/Labels.ts";
import type { ModuleUse } from "../../api/types/ModuleUse.ts";
import type { PatternProblem } from "../../api/types/PatternProblem.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { TABLES } from "../../api/types/catalogue.ts";
import { calendarDate, fileSize, list, sinceDay } from "../../ui/format.ts";
import { named, tableName, titleText, ownName } from "../names.ts";
import formats from "./formats.ts";
import forms from "./forms.ts";
import formulas from "./formulas.ts";
import legal from "./legal.ts";
import links from "./links.ts";
import objects from "./objects.ts";
import workflows from "./workflows.ts";
import { actionFailed, capital, enumeration, type FailureTexts, number, offFormat, type PermissionTexts, plural, type ReasonTexts, sentence } from "../words.ts";

export const failures: FailureTexts = {
  unreachable: "Il server non risponde. Controlli la connessione e riprovi.",
  unreadable: "Il server non risponde correttamente. Riprovi tra un momento.",
  internal: "Si è verificato un problema sul server. Riprovi tra un momento.",
  unavailable: "Questa azienda non è disponibile al momento. Riprovi tra un istante.",
  unfinished: "L'accesso non è stato completato. Ricominci.",
  unauthorized: "La sessione è terminata. Acceda di nuovo.",
  forbidden: "Non è autorizzato a farlo.",
  too_many_attempts: "Troppi tentativi. Attenda qualche minuto e riprovi.",
  too_many_calls: "Troppe chiamate in un minuto. Attenda un momento e riprovi.",
  too_slow: "La risposta richiede troppo tempo. Chieda meno dati alla volta, o riprovi tra un istante.",
  identity_provider: "Il servizio di accesso non ha risposto come previsto. Riprovi.",
  not_found: "Non trovato. L'elemento potrebbe essere stato eliminato.",
  invalid: "Questo valore non è accettato.",
  conflict: "Nel frattempo c'è stata una modifica. Ricarichi la pagina.",
  bad_request: "La richiesta non è stata compresa. Ricarichi la pagina e ricominci.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "personalizzare le proprietà delle schede",
  "schemas.create_modules": "creare moduli",
  "guards.write": "creare e modificare i guard",
  "feed.read": "leggere i dati per i report",
  "views.export": "esportare in un foglio di calcolo",
  "imports.run": "importare un file Excel o CSV",
  "relations.write": "aggiungere e modificare i tipi di relazione",
  "workflows.force": "forzare una fase di un workflow",
  "presets.write": "creare e modificare i preset",
  "accounts.read": "vedere le aziende",
  "accounts.write": "modificare le aziende",
  "accounts.archive": "archiviare le aziende",
  "accounts.merge": "unire le aziende",
  "contacts.read": "vedere i contatti",
  "contacts.write": "modificare i contatti",
  "contacts.archive": "archiviare i contatti",
  "contacts.merge": "unire i contatti",
  "api.connect_agent": "collegare un agente",
  "api.create_key": "creare una chiave API",
  "api.manage_connections": "gestire le connessioni API",
  "reports.create": "creare report",
  admin: "amministrare la società",
  member: "essere membro della società",
  manage_site: "amministrare il CRM",
};

/** What else comes with some of them. */
export const permissionHelp: Partial<PermissionTexts> = {
  "schemas.create_modules":
    "Può anche salvare una versione in un ambiente di prova. Applicare in produzione resta compito dell'amministratore.",
  "feed.read":
    "Può dare a un programma come Excel una chiave che legge ciò che un amministratore ha scelto di esporre, tra le schede che vede lui stesso.",
  "views.export":
    "Può portare via in un file Excel ciò che gli elenchi e le tabelle mostrano. Un file non segue più alcun diritto.",
  "imports.run":
    "Configura le importazioni e le rilancia, senza superare gli altri suoi diritti: compila solo gli oggetti che può modificare.",
  "relations.write":
    "Anche in produzione, subito e senza versione. Per collegare due schede basta il permesso di modificare la scheda.",
  "workflows.force":
    "Fa passare una scheda alla fase successiva senza che la condizione sia soddisfatta, indicando un motivo. Se il pulsante è riservato ad alcuni ruoli, gliene serve uno.",
  "api.connect_agent":
    "Può lasciare che un agente, come Claude, lavori al suo posto, senza superare i propri permessi.",
  "api.create_key":
    "Può dare a un altro software una chiave che lavora al suo posto, senza superare i propri permessi. Una chiave si copia e si trasmette.",
  "api.manage_connections":
    "Può vedere le connessioni API di tutta la società, e interromperle.",
  "reports.create":
    "Crea i suoi report in Superset. Lì vede solo le schede e i campi che vede nel CRM.",
};

const patternProblems: Record<PatternProblem, string> = {
  class_unclosed: "una parentesi «[» non è chiusa.",
  group_unclosed: "una parentesi «(» non è chiusa.",
  group_unopened: "una parentesi «)» non è aperta.",
  repetition: "una ripetizione tra graffe «{ }» non è corretta.",
  nothing_to_repeat: "«*», «+», «?» o «{» non segue nulla da ripetere.",
  range: "tra parentesi quadre, un intervallo è al contrario, come «9-0».",
  escape: "una barra «\\» è seguita da un segno sconosciuto.",
  unsupported: "usa una scrittura che il CRM non accetta, come «(?=» o «\\1».",
  other: "il CRM non la capisce.",
};

const day = (date: string) => (date === "today" ? "oggi" : calendarDate(date));

/** What leads from a module to another one. */
function thing(use: ModuleUse): string {
  if ("field" in use) return `il campo «${named(use.field)}»`;
  if ("table" in use) return `la tabella «${named(use.table)}»`;
  if ("page" in use) return `la pagina «${named(use.page)}»`;
  if ("guard" in use) return `il guard «${named(use.guard)}»`;
  if ("screen" in use) return `la schermata «${named(use.screen)}»`;
  if ("form" in use) return `la forma «${named(use.form)}»`;
  if ("fill" in use) return `la compilazione di «${named(use.fill)}»`;
  if ("workflow" in use) return `il workflow «${named(use.workflow)}»`;
  if ("automation" in use) return `l'automatismo «${named(use.automation)}»`;
  if ("transaction" in use) return `la transazione «${named(use.transaction)}»`;
  if ("public_form" in use) return `il modulo pubblico «${named(use.public_form)}»`;
  if ("date_rule" in use) return `la data «${named(use.date_rule)}» di un evento`;
  if ("duplicate_rule" in use) return `la regola sui duplicati «${named(use.duplicate_rule)}»`;
  if ("service" in use) return `il servizio «${named(use.service)}»`;
  return `il widget «${named(use.widget)}»`;
}

const uses = (all: Usage[]) => enumeration(all.map(({ labels }) => `«${named(labels)}»`));
const things = (uses: ModuleUse[]) => enumeration(uses.map(thing));
const quotedAll = (all: Labels[]) => enumeration(all.map((one) => `«${named(one)}»`));

/** Without a name, that of the program. */
const owner = (by: Labels | null) => (by ? `il modulo «${named(by)}»` : "il modulo di base");

export const reasons: ReasonTexts = {
  required: "Da compilare.",
  too_long: ({ max }) => `Al massimo ${number(max)} caratteri.`,
  forbidden_character: "Contiene un carattere non consentito.",
  invalid_email: "Questo indirizzo e-mail non è valido.",
  out_of_range: ({ min, max }) => `Tra ${number(min)} e ${number(max)}.`,
  record_changed: "Nel frattempo qualcun altro ha modificato questa scheda.",
  list_changed: "Nel frattempo l'elenco è cambiato. Ricominci.",
  message_not_in_error: "Questo messaggio non è più in errore: è appena stato rielaborato o abbandonato.",
  message_replaying: "Questo messaggio è in corso di rielaborazione.",
  message_anonymised: "Questo messaggio è stato anonimizzato: non può più essere rielaborato.",
  message_erased: "Questo messaggio è stato cancellato: non può più essere rielaborato.",
  chain_too_long: ({ max }) =>
    `Troppe reazioni a catena: ${number(max)} al massimo. Verifichi che dei workflow non si riavviino a vicenda.`,
  missing_permission: ({ permission }) =>
    // Those about the objects of a company have no name here.
    permission in permissions
      ? `Le manca questa autorizzazione: ${permissions[permission as keyof PermissionTexts]}.`
      : failures.forbidden,
  invalid_tenant: "Questa società non esiste.",
  missing_tenant: "Occorre indicare di quale società si tratta.",
  other_tenant_token: "Questo accesso è riservato a un'altra società.",
  no_access: "Il Suo accesso non apre questa società.",
  single_tenant_session: "Il Suo accesso apre una sola società.",
  last_administrator: "Deve restare almeno un amministratore.",
  unknown_role: "Questo ruolo non esiste.",
  unknown_profile: "Questo profilo non esiste.",
  unknown_team: "Questo team non esiste.",
  team_named: "Alcune schede hanno questo team: indichi quale lo sostituisce, o nessuno.",
  not_in_team: "Questa persona non è nel team di questo campo.",
  several_ticked: ({ count }) =>
    `${plural(count, "scheda ha", "schede hanno")} più righe spuntate: confermi che resti spuntata solo la più recente.`,
  always_one: "Una riga deve sempre averlo: ne spunti un'altra.",
  replacement_needed: "Indichi quale riga la sostituisce.",
  unknown_replacement: "Questa riga non può sostituirla.",
  opens_records: ({ count }) =>
    `${count} ${Number(count) === 1 ? "scheda si apre" : "schede si aprono"} alle persone indicate: lo confermi.`,
  unknown_member: "Questa persona non è membro della società.",
  absence_over: "Questo giorno è già passato.",
  owner_out_of_sight:
    "Non vedrebbe più questa scheda. Scelga sé stesso, o qualcuno di cui vede le schede.",
  unknown_permission: ({ name }) => `L'autorizzazione «${name}» non esiste.`,
  role_name_taken: "Esiste già un ruolo con questo nome.",
  profile_name_taken: "Esiste già un profilo con questo nome.",
  team_name_taken: "Esiste già un team con questo nome.",
  access_profile_name_taken: "Uno dei Suoi profili di accesso ha già questo nome.",
  nothing_allowed: "Selezioni almeno un permesso: senza nessuno, questo profilo di accesso non permetterebbe nulla.",
  accesses_for_people: "Un'applicazione non ha accesso alle connessioni né ai profili di accesso: solo la persona li gestisce.",
  last_access_profile: "È il Suo ultimo profilo di accesso, e alcune connessioni lo usano. Ne crei un altro, o le interrompa prima.",
  unknown_access_profile: "Questo profilo di accesso non esiste più. Ne scelga un altro.",
  last_day_over: "Scelga oggi o un giorno futuro.",
  reports_for_a_year: ({ latest }) => `Una chiave che legge i dati per i report dura al massimo un anno: scelga una fine non oltre il ${calendarDate(latest)}.`,
  reports_need_key: "Questi dati si leggono solo con una chiave API.",
  unknown_exposed_object: "Questo oggetto non esiste o non può essere esposto.",
  unknown_exposed_column: ({ name }) => `La colonna «${name}» non esiste più. Ricarichi la pagina.`,
  view_key_format: "Usi lettere minuscole senza accenti, cifre e «_», iniziando con una lettera.",
  view_key_taken: ({ key }) => `Il nome tecnico «${key}» è già usato da un oggetto o da un'altra vista.`,
  report_view_exists: ({ name }) => `Un'altra vista si chiama già «${name}».`,
  view_guard_about_me:
    "Questo guard contiene «sono io»: ciò che esce cambierebbe secondo il proprietario della chiave. Ne scelga un altro.",
  report_tool_stopped:
    "Superset non risponde. Il resto del CRM funziona: riprovi tra qualche minuto.",
  no_report_readers:
    "Il server di questo database non permette al CRM di creare gli account di lettura dei report. Chieda all'amministratore del CRM.",
  snowflake_account_format: "Indichi il nome dell'account, per esempio «miaorg-mioaccount», o il suo indirizzo in snowflakecomputing.com.",
  snowflake_name_format: "Usi lettere senza accenti, cifre e «_», iniziando con una lettera.",
  snowflake_not_linked: "Nessun account Snowflake è collegato.",
  snowflake_not_tried: "Provi prima la connessione.",
  snowflake_silent: "Snowflake non risponde. Verifichi il nome dell'account.",
  snowflake_closed: ({ message }) => "Snowflake rifiuta l'accesso al CRM. Verifichi che lo script sia stato eseguito." + (message && ` (${message})`),
  snowflake_refuses: ({ code, message }) => `Snowflake ha rifiutato la richiesta: ${message} (${code})`,
  snowflake_unread: "Il CRM non è riuscito a preparare i dati.",
  view_guard_missing: ({ name }) => `La vista «${named(name)}» usa un guard che non c'è.`,
  invalid_agent_request: "Questa richiesta non è valida. Nulla è stato autorizzato. Ricominci dall'applicazione.",
  key_in_address: "Una chiave non si scrive mai in un indirizzo: la invii nell'intestazione Authorization. Interrompa questa, e ne crei un'altra.",
  for_screens: () => "Questo indirizzo è riservato alle schermate del CRM. Un'applicazione chiama quelli che iniziano con /api/v1.",
  already_member: "Questa persona ha già accesso alla società.",
  already_administrator: "Questa persona amministra già questo account cliente.",
  already_invited: "C'è già un invito in attesa per questa persona. Lo annulli per crearne un altro.",
  slug_taken: ({ free }) => `Questo indirizzo è già in uso.${free ? ` Provi ad esempio ${free}.` : ""}`,
  slug_reserved: "Questo indirizzo è riservato.",
  slug_format: "Da 2 a 40 caratteri: minuscole senza accenti, cifre e trattini.",
  culture_required: "Mantenga almeno una lingua.",
  closed_culture: "Questa lingua non è disponibile nella società.",
  level_out_of_range: ({ least, most }) => `Scegli un livello da ${least} a ${most}.`,
  levels_reversed: "La cella più piccola non può essere più grande della più grande.",
  not_geojson: ({ line }) => line > 0 ? `Questo file non è un GeoJSON leggibile: si ferma alla riga ${number(line)}.` : "Questo file non è GeoJSON.",
  no_contour: "Questo file non ha alcun contorno: solo punti o linee, o niente.",
  other_coordinates: ({ system }) => `Questo file non è in latitudine e longitudine${system ? ` (indica ${system})` : ""}. Esportalo in WGS 84 (EPSG:4326).`,
  no_space_for_zones: "Non c'è abbastanza spazio per questo file.",
  property_missing: ({ name }) => `Il file non ha la proprietà «${name}».`,
  identifier_missing: "Indica quale proprietà è l'identificativo delle zone.",
  role_taken: "Una sola proprietà può essere l'identificativo e una sola il nome.",
  property_name_taken: "Un'altra proprietà ha già questo nome.",
  zone_set_name_taken: "Un altro insieme ha già questo nome.",
  zones_not_ready: "Le celle di questo file sono ancora in calcolo.",
  no_zone_ready: "Nessuna zona è pronta per essere salvata.",
  zone_file_changed: "Questo file è già stato salvato o sostituito.",
  unknown_country: "Paese sconosciuto.",
  unknown_currency: "Valuta sconosciuta.",
  currency_not_accepted: "La società non accetta questa valuta.",
  reference_currency: "È la valuta di riferimento. Ne imposti prima un'altra come riferimento.",
  already_installed: "Il CRM è già installato. Acceda.",
  password_length: ({ min, max }) => `Da ${number(min)} a ${number(max)} caratteri.`,
  wrong_credentials: "E-mail o password errata.",
  code_expected: "Inserisca anche il Suo codice.",
  wrong_code: "Questo codice non è corretto. Cambia ogni 30 secondi: usi l'ultimo.",
  code_key_expired: "Questa immagine è scaduta. Ricominci per averne un'altra.",
  code_required: "Questa società richiede un codice oltre alla password.",
  provider_required: ({ provider }) => `In questa società si entra solo con ${provider}.`,
  own_entrance_first: "Prima entri una volta con questo servizio e attivi il Suo codice: altrimenti potrebbe restare chiuso fuori.",
  provider_imposed: "In questa società si entra solo con questo servizio. Permetta prima di entrare in un altro modo.",
  unknown_person: "Nessuno ha questo indirizzo e-mail.",
  no_code: "Questa persona non ha un codice.",
  invalid_challenge: "L'accesso non è stato completato. Ricominci.",
  invalid_invitation: "Questo invito non è più valido.",
  invalid_password_link: "Questo link non serve più. Durava 1 ora e serviva una sola volta.",
  invalid_address: "È atteso un indirizzo completo, che inizi con https://, senza password né parametri.",
  no_general_address: "Il CRM non conosce il proprio indirizzo: non può inviare un link.",
  no_mailer: "Il CRM non invia e-mail al momento.",
  storage_taken: "Un altro CRM conserva già qui i suoi backup. Scelga un bucket riservato a questo.",
  invalid_color: "È atteso un colore, come #1b7a43.",
  not_a_picture: "È attesa un'immagine PNG o JPEG.",
  file_too_large: ({ max }) => `File troppo pesante: ${fileSize(max)} al massimo.`,
  file_kind_refused: "Questo tipo di file non è accettato. Un programma, uno script o una pagina web viene sempre rifiutato.",
  not_that_kind: ({ extension }) => `Questo file non è un ${extension.toUpperCase()}.`,
  file_with_macros: "Questo documento contiene macro, cioè piccoli programmi. Lo salvi senza.",
  empty_file: "Questo file è vuoto.",
  images_only: "Questo campo accetta solo immagini.",
  documents_only: "Questo campo accetta solo documenti, non immagini.",
  file_gone: "Questo file non esiste più.",
  files_unavailable: "I file non sono raggiungibili al momento. Avvisi l'amministratore.",
  disk_full: "Non c'è più spazio. Avvisi l'amministratore.",
  already_joined: "Ha già accesso a questa società. Acceda.",
  account_exists: "Esiste già un accesso con questa e-mail. Inserisca la relativa password.",
  no_password: "Questa e-mail accede senza password. Ne chieda una al supporto del CRM, poi riapra questo link.",
  not_installed: "Il CRM non è ancora installato. Prima il suo amministratore deve creare il proprio accesso.",
  terms_not_accepted: "Accetti le condizioni generali d'uso per creare il Suo account.",
  terms_outdated: "Le condizioni sono appena cambiate. Legga la nuova versione, poi la accetti.",
  terms_to_accept: "Accetti le condizioni d'uso per continuare.",
  legal_information_missing: ({ fields }) =>
    `In questo testo manca: ${list(fields.map((field) => legal.fields[field]))}.`,
  legal_text_changed: "Qualcuno ha appena modificato questo testo. Ricarichi la pagina per vedere la sua versione.",
  email_taken: "Esiste già un accesso con questa e-mail. Acceda.",
  customer_exists: "Ha già un account cliente.",
  no_resources: "Il Suo account cliente non ha ancora risorse. L'amministratore del CRM deve assegnargliene.",
  tenant_limit_reached: ({ max }) => `Il Suo account cliente ha raggiunto il limite: ${max} società.`,
  space_full: "Il Suo account cliente non ha più spazio per una nuova società. Lo chieda all'amministratore del CRM.",
  entry_blocked: "L'inserimento è bloccato: lo spazio della società è pieno. Può ancora consultare ed eliminare.",
  providers_disabled: "L'accesso tramite un altro servizio non è attivo su questo CRM.",
  unknown_provider: "Questo servizio di accesso non esiste o non è più attivo.",
  provider_name_taken: "Esiste già un servizio di accesso con questo nome.",
  no_provider_there: "Nessun servizio di accesso risponde a questo indirizzo.",
  identity_taken: "Questa identità è già collegata a un'altra persona.",
  email_domain_format: ({ name }) => `«${name}» non è un dominio e-mail. Esempio: norelia.fr`,
  email_domain_taken: ({ name, provider }) => `Le e-mail di ${name} vanno già a ${provider}.`,
  secret_refused:
    "Il servizio di accesso rifiuta questo segreto. Forse è scaduto o è stato copiato male. Presso Microsoft serve il suo «Valore», non il suo «ID».",
  provider_not_tested: "Prima provi questo accesso.",
  only_entrance:
    "Nessun amministratore potrebbe più entrare. Prima un amministratore deve avere una password o un altro servizio.",
  other_tenant_invitation: "Questo invito riguarda un'altra società.",
  invited_email_expected: "Acceda con l'indirizzo e-mail che è stato invitato.",
  sign_in_expired: "Questo accesso è scaduto. Ricominci.",
  host_format: "Occorre un nome di dominio, come yoops.org.",
  site_name_format: ({ name }) =>
    `«${name}» non è possibile: minuscole senza accenti, cifre e trattini.`,
  too_many_names: ({ max }) => `Al massimo ${number(max)} nomi.`,
  site_name_used: ({ name, tenant }) => `«${name}» è già l'indirizzo di ${tenant}.`,
  no_secret_key:
    "Il CRM non può conservare password: è stato avviato senza chiave di cifratura (CRM_SECRET_KEY).",
  registry_name_taken: "Un registro ha già questo nome.",
  registry_exists: ({ name }) => `Questo indirizzo è già autorizzato con il nome «${name}».`,
  registry_address_format: "Serve l'indirizzo di un registro, come ghcr.io/esempio.",
  registry_not_https: "L'indirizzo deve essere in https: ciò che ne arriva deve essere protetto.",
  registry_not_there: "Nessun registro a questo indirizzo.",
  registry_silent: "Il registro non risponde.",
  registry_not_public:
    "Questo indirizzo porta a una rete interna. Solo un'impostazione del server può autorizzarlo (CRM_REGISTRY_ALLOW_PRIVATE_NETWORK).",
  registry_key_refused: "Il registro rifiuta la chiave.",
  registry_refuses: ({ status }) => `Il registro rifiuta la richiesta (codice ${status}).`,
  registry_unreadable: "Il registro invia una risposta incompleta o che il CRM non sa leggere.",
  registry_in_use: ({ count }) =>
    `${plural(count, "servizio viene", "servizi vengono")} da questo registro: non si può cambiare niente.`,
  registry_uses_unknown: ({ count }) =>
    `${plural(count, "azienda non risponde", "aziende non rispondono")}: impossibile sapere se usano questo registro. Riprovate più tardi.`,
  registry_gone: "Questo registro non è più autorizzato.",
  package_format: "Serve il nome di un pacchetto: minuscole, cifre, trattini e /.",
  package_outside: ({ address }) => `Questo pacchetto non è in ciò che è autorizzato (${address}).`,
  package_missing: "Questo pacchetto o questa versione non esiste nel registro.",
  package_private:
    "Il registro non lascia leggere questo pacchetto: non esiste, o chiede una chiave.",
  package_not_service: "Questo pacchetto non contiene un servizio del CRM.",
  package_too_big: ({ max }) => `Questo file è troppo grande: ${number(max)} MB al massimo.`,
  version_format: "Serve un numero di versione, come 1.4.0.",
  server_name_taken: "Una connessione ha già questo nome.",
  server_exists: ({ name }) =>
    `Questo server è già connesso con il nome «${name}».`,
  server_host_format: "È atteso solo un indirizzo, come db.esempio.it, senza https:// né porta.",
  server_unreachable: "Nessun server PostgreSQL risponde a questo indirizzo e a questa porta.",
  server_unencrypted: "Questo server non accetta connessioni cifrate. Attivi SSL in PostgreSQL.",
  server_refuses:
    "Il server rifiuta l'accesso. Verifichi l'utente, la password e che il server accetti le connessioni del CRM.",
  server_fails: ({ code }) =>
    `Il server ha risposto con un errore (codice PostgreSQL ${code}).`,
  server_cannot_create: "Questo utente non ha il diritto di creare database (CREATEDB).",
  server_too_old: ({ found, min }) =>
    `Questo server ha PostgreSQL ${found}. Serve la versione ${min} o una successiva.`,
  server_in_use: ({ count }) =>
    `Questo server contiene ancora ${plural(count, "database", "database")}. Non può essere rimosso.`,
  server_allocated: ({ count }) =>
    `Questo server è assegnato a ${plural(count, "account cliente", "account cliente")}. Non può essere rimosso.`,
  server_gone: "Questo server è appena stato rimosso. Ne scelga un altro.",
  server_lacks_databases: ({ count }) =>
    `A questo indirizzo mancano: ${plural(count, "database aziendale", "database aziendali")}.`,
  main_server: "È il server del CRM stesso: la sua connessione non si cambia qui.",

  repository_address: "È atteso un indirizzo che inizi con https://, senza password al suo interno.",
  repository_unreachable: "Nulla risponde all'indirizzo del repository git.",
  repository_not_found: "Nessun repository git a questo indirizzo, oppure la chiave non permette di vederlo.",
  repository_key_refused: "La chiave di accesso è rifiutata. Forse è scaduta o è stata copiata male.",
  repository_read_only: "La chiave permette di leggere, ma non di scrivere. Nel suo servizio git, le dia il diritto di scrivere in questo repository.",
  repository_used: "Questo repository contiene già versioni di impostazioni. Ne usi un altro, vuoto.",
  repository_branch: "Questo nome di branch non è possibile. Usi lettere senza accenti, cifre, trattini o punti.",
  repository_branch_used: "Questo branch contiene già altro oppure è quello di una copia. Scelga un altro nome.",
  repository_changed: "Il repository git è cambiato: qualcuno ha modificato un branch del CRM o un'etichetta di versione. Li ripristini com'erano oppure colleghi un repository vuoto.",
  repository_rejects: "Il repository git rifiuta ciò che il CRM invia. Verifichi che i branch del CRM non siano protetti.",
  repository_key_needed: "L'indirizzo è cambiato: inserisca la chiave di accesso di questo repository.",
  settings_locked: "Qui le impostazioni sono bloccate. Si modificano in una copia.",
  only_in_copy: "Si modifica in un ambiente di prova, poi si applica in produzione.",
  only_people: "Può farlo solo una persona, dallo schermo.",
  anonymised: "Questa persona è anonimizzata: la sua scheda non si può più modificare.",
  records_paused: "Le impostazioni sono in corso di aggiornamento. L'inserimento torna tra un istante: ciò che ha scritto resta qui.",
  no_open_batch: "Le impostazioni di questa copia non sono più in corso di modifica.",
  copy_behind: ({ version }) => `Questa copia non ha le ultime impostazioni (versione ${version}). Le prenda prima dalla pagina della copia.`,
  other_batch_open: ({ environment, since }) => `Le impostazioni sono in corso di modifica nella copia «${environment}»: la modifica è iniziata ${sinceDay(since, (day) => `il ${day}`)}. Solo una copia alla volta può cambiarle.`,
  batch_open: "Le impostazioni di questo ambiente sono in corso di modifica. Finisca, poi lo copi.",
  copy_in_progress: "Una copia di questo ambiente non è terminata. Attenda che sia pronta oppure la abbandoni.",
  nothing_to_apply: "Questo ambiente ha già questa versione.",
  version_changed: "Questa copia è cambiata nel frattempo. Guardi di nuovo che cosa cambierà.",
  update_in_progress: "Le impostazioni sono in corso di aggiornamento. Attenda che sia finito.",
  used_settings: "Alcune schede usano un'impostazione che scompare. Indichi che cosa farne.",
  several_values: ({ count }) =>
    `${plural(count, "scheda ha", "schede hanno")} più valori: li corregga prima.`,
  several_values_of: ({ name, count }) =>
    `«${titleText(name)}»: ${plural(count, "scheda ha", "schede hanno")} più valori. Li corregga prima.`,
  duplicates_of: ({ name, duplicates }) =>
    `«${titleText(name)}»: ${plural(duplicates.count, "scheda è duplicata", "schede sono duplicate")}. Le corregga prima.`,
  value_taken: "Un'altra scheda ha appena preso questo valore.",
  copy_refuses: "Questo non si fa in una copia, ma in produzione.",
  no_repository: "Per creare una copia serve un repository git: conserva ogni versione delle impostazioni.",
  no_copy_resources: "Il Suo account cliente non ha ancora diritto a copie. L'amministratore del CRM può assegnarne.",
  copy_limit_reached: ({ max }) => `Il Suo account cliente ha raggiunto il limite: ${plural(max, "copia", "copie")}. L'amministratore del CRM può aumentarlo.`,
  copy_space_full: "Le Sue copie non hanno più spazio. Lo chieda all'amministratore del CRM.",
  copy_name_taken: "Un ambiente ha già questo nome.",
  person_expected: "Solo una persona connessa può creare una copia.",

  key_format: "Chiave: una lettera, poi lettere senza accenti, cifre o trattini bassi.",
  key_taken: ({ key }) => `La chiave «${key}» è già in uso.`,
  column_exists: ({ name, table }) =>
    // Not the table of an object that the company made.
    table in TABLES
      ? `Il campo «${name}» esiste già nella tabella ${tableName(table)}.`
      : `Il campo «${name}» esiste già.`,
  property_exists: ({ name, archived }) =>
    `La proprietà «${name}» esiste già.${archived ? " È archiviata: la ripristini." : ""}`,
  property_used: "Alcune schede usano questa proprietà: la archivi.",
  table_busy: "Alcune persone stanno lavorando su queste schede. Riprovi tra un istante.",
  too_many_properties: "Questa tabella ha raggiunto il numero massimo di proprietà.",
  nested_only_in_groups: "Solo un gruppo di campi può contenerne altri.",
  link_mismatch: "Scelga l'oggetto a cui porta questo campo.",
  link_not_here: "Un gruppo di campi non può contenere un collegamento a un oggetto.",
  group_not_here: "Un evento non contiene gruppi di campi.",
  event_key_taken: ({ key, name, module, archived }) =>
    `La chiave «${key}» è già quella dell'evento «${named(name)}», nel modulo «${named(module)}»${archived ? ", che è archiviato" : ""}. Scelga un altro nome in inglese.`,
  unknown_workflow: ({ key }) => `Il workflow «${key}» non esiste più in questo modulo.`,
  unknown_business_event: "Questo evento non esiste più.",
  event_out_of_reach: ({ module }) =>
    `Questo modulo non dice di aver bisogno del modulo «${module}», che apporta questo evento.`,
  event_not_filled: () => "Alcuni punti attivano questo evento senza compilare questo campo.",
  type_in_use: "Alcune schede hanno già un valore in questo campo: con un altro tipo andrebbe perso. Archivi questo campo e ne crei un altro.",
  group_stays: "Un gruppo di campi non cambia tipo, e nessun altro campo diventa un gruppo.",
  unknown_schema: "Questo gruppo di campi non esiste.",
  schema_in_itself: "Un gruppo non può contenere se stesso.",
  table_schema: "I campi di una tabella non possono fare da gruppo.",
  no_custom_properties: "Questa tabella non accetta proprietà.",
  unknown_property: "Questa proprietà non esiste.",
  list_expected: "Occorre un elenco.",
  too_many_items: ({ max }) => `Al massimo ${number(max)} valori.`,
  text_expected: "Occorre un testo.",
  number_expected: "Occorre un numero.",
  boolean_expected: "Occorre sì o no.",
  date_expected: "Occorre una data.",
  file_expected: "Occorre un file.",
  file_not_here: "Un file non va né in un gruppo di campi né in un evento.",
  group_expected: "Occorre un gruppo di campi.",
  unknown_record: "Questa scheda non esiste, o lei non può vederla.",
  linked_record_archived: "Questa scheda è archiviata: ne scelga un'altra.",
  linked_record_off_guard: ({ guard }) => `Questa scheda non soddisfa «${named(guard)}».`,
  not_reference: "Scelga un dato fornito con il modulo.",
  reference_linked: ({ name }) => `«${name}» ha un collegamento a questo dato. Prima lo rimuova.`,

  unknown_account: "Questa azienda non esiste.",
  group_in_itself: "Un'azienda non può dipendere da sé stessa, né da un'azienda che già dipende da lei.",

  list_mismatch: "Scelga un elenco di valori.",
  list_exists: ({ name }) => `L'elenco «${name}» esiste già: lo scelga, o cambi il nome.`,
  list_used: "Un campo usa questo elenco: non si può eliminare.",
  list_has_fields: ({ count }) => objects.listStays(count),
  supplied_by_crm: "Fornito dal CRM: non si può eliminare.",
  personal_by_module: "Impostato dal modulo: questo contrassegno non si può togliere.",
  of_another_module: links.elsewhere,
  field_has_values: "Alcune schede hanno già un valore: questo campo si archivia, non si elimina.",
  only_on_screen: "Per ora può farlo solo una persona, sullo schermo.",
  duplicate_value: "Questo valore è già scelto.",
  unknown_value: "Questo valore non esiste.",
  value_archived: "Questo valore è stato ritirato dall'elenco, da solo o con quello che lo contiene.",
  value_key_format: "Chiave: minuscole senza accenti, cifre o trattini bassi.",
  value_exists: ({ name, withdrawn }) =>
    `«${name}» ${withdrawn ? "è stato ritirato da questo elenco: lo reinserisca." : "esiste già in questo elenco."}`,
  value_in_itself: "Un valore non può essere inserito in se stesso.",
  too_many_levels: ({ max }) => `La gerarchia ha al massimo ${max} livelli.`,
  last_value: "Deve restare almeno un valore.",

  module_key_taken: ({ key, name, archived }) =>
    archived
      ? "Un modulo archiviato ha già questa chiave. Lo ripristini o scelga un altro nome in inglese."
      : `La chiave «${key}» è già quella del modulo «${named(name)}». Cambi il nome in inglese.`,
  module_key_reserved: ({ key }) =>
    `La chiave «${key}» è riservata al CRM. Cambi il nome in inglese.`,
  module_exists: ({ name }) => `Esiste già un modulo chiamato «${name}»: scelga un altro nome.`,
  unknown_module: ({ key }) => `Il modulo «${key}» non esiste più.`,
  module_circle: ({ path }) => {
    const names = path.map(named);
    const [from, to] = [names[0], names.at(-1)];
    const between = names.slice(1, -1).map((name) => `«${name}»`);
    if (names.length < 2) return "Un modulo non può avere bisogno di se stesso.";
    if (between.length === 0) {
      return `«${from}» ha già bisogno di «${to}». Due moduli non possono avere bisogno l'uno dell'altro.`;
    }
    const through = enumeration(between);
    return `«${from}» ha già bisogno di «${to}», attraverso ${through}. Due moduli non possono avere bisogno l'uno dell'altro.`;
  },
  module_in_use: ({ by, uses }) =>
    `«${named(by)}» usa ancora questo modulo: ${things(uses)}. Prima lo rimuova.`,
  module_archived: "Questo modulo è archiviato: prima lo ripristini.",
  module_needed: ({ by, archived, uses }) => {
    if (archived) {
      return `Il modulo «${named(by)}», anch'esso archiviato, ha bisogno di questo. Prima lo elimini definitivamente.`;
    }
    return uses.length > 0
      ? `Il modulo «${named(by)}» ha bisogno di questo: ${things(uses)}. Elimini prima «${named(by)}», oppure rimuova ciò, poi deselezioni questo modulo in «Ha bisogno di».`
      : `Il modulo «${named(by)}» ha bisogno di questo. Elimini prima «${named(by)}», oppure deselezioni questo modulo in «Ha bisogno di».`;
  },
  guard_needed: ({ guard, by, used }) =>
    `Anche il guard «${named(guard)}» se ne andrebbe, ma ${owner(by)} lo usa: ${thing(used)}. Prima lo rimuova da lì.`,
  object_needed: ({ by, used }) =>
    `${capital(owner(by))} lo usa ancora: ${thing(used)}. Prima rimuova quel collegamento.`,
  object_key_taken: ({ key, name, archived }) =>
    archived
      ? "Un oggetto archiviato ha già questa chiave. Lo ripristini o scelga un altro nome in inglese."
      : `La chiave «${key}» è già quella dell'oggetto «${named(name)}». Cambi il nome in inglese.`,
  object_key_reserved: ({ key }) =>
    `La chiave «${key}» è riservata al CRM. Cambi il nome in inglese.`,
  object_exists: ({ name }) => `Esiste già un oggetto chiamato «${name}»: scelga un altro nome.`,
  unknown_object: "Questo oggetto non esiste più.",
  object_out_of_reach: ({ module }) =>
    module === "base"
      ? "Questo oggetto è del modulo di base: lo selezioni in «Ha bisogno di»."
      : `Questo oggetto è di un altro modulo, con chiave «${module}».`,
  table_key_taken: ({ key, name }) =>
    name
      ? `La chiave «${key}» è già quella di «${ownName(name)}», in questo oggetto. Cambi il nome in inglese.`
      : `La chiave «${key}» è riservata al CRM. Cambi il nome in inglese.`,
  table_exists: ({ name }) => `Una tabella di questo oggetto si chiama già «${name}»: scelga un altro nome.`,
  archived_record: "Questa scheda è archiviata: la ripristini per modificarla.",
  record_merged: "Questa scheda è stata unita a un'altra: non cambia più.",
  merge_choice: "Scelga quale tenere.",
  merged_with_its_group: "Un'azienda non può essere unita alla sua azienda principale. Prima le separi.",
  merge_same_record: "Scelga un'altra scheda: è la stessa.",
  merge_archived: "Una scheda archiviata non può essere unita.",
  merge_unseen: "Per unire due schede bisogna vederle entrambe.",
  specialization_inactive: ({ specialization, guard }) =>
    `«${named(specialization)}» non si applica a questa scheda${guard ? `: non soddisfa «${named(guard)}»` : ""}. Le sue informazioni non si possono più modificare.`,
  only_for_specialization: "Solo una specializzazione può avere un guard.",
  duplicate: ({ fields, record }) =>
    `Un'altra scheda ha già ${fields.length === 1 ? "lo stesso valore" : "gli stessi valori"} in ${quotedAll(fields)}${record ? `: ${record.name}` : ""}.`,
  archived_twins: () => "Una scheda archiviata ha già questi valori.",
  duplicates_exist: ({ duplicates }) =>
    `Queste impostazioni non vanno ancora bene: ${plural(duplicates.count, "scheda è duplicata", "schede sono duplicate")}.`,
  not_comparable: "Questo campo non può essere confrontato.",
  duplicate_rule_exists: ({ name }) => `Una regola si chiama già «${name}». Scelga un altro nome.`,
  rule_field_missing: ({ rule }) => `La regola «${named(rule)}» confronta un campo che non esiste.`,
  retention_date_missing: ({ object }) => `La conservazione di «${named(object)}» si conta a partire da una data che non esiste.`,
  rule_list_missing: ({ rule }) => `La regola «${named(rule)}» ignora le parole di un elenco che non esiste.`,
  similar_records: () => "Alcune schede somigliano a questa: non è stato salvato nulla.",
  list_out_of_reach: ({ name, module }) =>
    module === "base"
      ? `Il campo «${named(name)}» usa un elenco del modulo di base: lo selezioni in «Ha bisogno di».`
      : `Il campo «${named(name)}» usa un elenco di un altro modulo, con chiave «${module}»: lo selezioni in «Ha bisogno di».`,
  needed_module_missing: ({ name, needed }) =>
    `«${named(name)}» ha bisogno di un modulo mancante, con chiave «${needed}». Lo aggiunga, oppure lo deselezioni nell'ambiente di prova.`,

  not_approvable: "Questo campo non può essere approvato da un'altra persona.",
  changes_wait: ({ count }) =>
    `${count} ${Number(count) === 1 ? "modifica di questo campo attende" : "modifiche di questo campo attendono"} un'approvazione: indichi se accettare o annullare.`,
  not_author: "Solo la persona che ha richiesto questa modifica può ritirarla.",
  own_change: "Nessuno approva la propria modifica.",
  not_approver: "Il suo ruolo non permette di approvare questa modifica.",
  change_decided: "Questa modifica non è più in attesa: qualcuno ha già risposto.",
  own_change_alone: "Lei è l'unica persona dell'azienda: confermi che approva la propria modifica.",
  calculated: "Questo campo è calcolato: non si può scrivere a mano.",
  not_with_formula: "Questa impostazione non va con un campo calcolato.",
  formula_not_here: "Si può calcolare solo un campo posto direttamente in una scheda o in una tabella collegata.",
  formula_pieces: "Questo calcolo non è leggibile. Lo componga con i pulsanti.",
  formula_sign_missing: "Manca un segno tra due valori.",
  formula_value_missing: "Manca un valore.",
  formula_parenthesis: "Una parentesi non è aperta o non è chiusa.",
  formula_too_deep: "Troppi calcoli uno dentro l'altro.",
  formula_not_numbers: ({ left, right }) => `Si possono sommare, sottrarre, moltiplicare e dividere solo numeri. Qui: ${formulas.kinds[left]} e ${formulas.kinds[right]}.`,
  formula_kind: ({ expected, found }) => `Qui serve ${formulas.kinds[expected]}, e non ${formulas.kinds[found]}.`,
  formula_result: ({ expected, found }) => `Il calcolo dà ${formulas.kinds[found]}, ma il campo si aspetta ${formulas.kinds[expected]}.`,
  formula_guard_personal: "Questo guard dipende dalla persona connessa, ma il risultato è lo stesso per tutti.",
  formula_chain: ({ max }) => `Questo calcolo ne segue troppi altri, uno dopo l'altro. Il massimo è ${max}.`,
  formula_loop: ({ path }) => `Questo calcolo dipende da se stesso: ${path.map(named).join(" → ")}.`,
  formula_personal: ({ field }) => `Il campo «${named(field)}» dice chi è qualcuno: serve solo nei calcoli della propria scheda.`,
  formula_broken: ({ field, why }) => `Il calcolo di «${named(field)}» non funzionerebbe più: ${why}`,
  number_not_here: "Solo un campo posto direttamente in una scheda o in una tabella collegata può ricevere un numero automatico.",
  not_with_number: "Questa impostazione non è compatibile con un numero automatico.",
  counter_fixed: "Il nome di un contatore non cambia più: delle regole lo usano.",
  counter_unknown: ({ counter }) => `Nessun contatore si chiama «${counter}».`,
  counter_used: ({ of }) => `La regola di «${named(of)}» conta con questo contatore: correggetela prima.`,
  number_rule_wrong: ({ line, detail }) => `La regola è scritta male${line ? `, riga ${line}` : ""}${detail ? `: ${detail}` : "."}`,
  number_rule_failed: ({ of, detail }) => `La regola di «${named(of)}» non dà alcun numero per questa scheda${detail ? `: ${detail}` : "."} Un amministratore deve correggere la regola.`,
  number_given: "Questo numero è dato dal CRM: non cambia più.",
  number_taken: ({ number, record }) => `«${number}» esiste già${record ? `: ${record.name}` : ""}.`,
  numbers_taken: ({ count, last }) => `${count} numeri di seguito sono già presi, fino a ${last}. La scheda non è salvata. Un amministratore fa avanzare «Prossimo numero», o corregge la regola se dà sempre lo stesso valore.`,
  records_numbered: ({ count }) => plural(count, "scheda esiste già e riceverà un numero: da confermare.", "schede esistono già e riceveranno un numero: da confermare."),
  values_replaced: ({ count }) => plural(count, "valore scritto a mano sarebbe sostituito: da confermare.", "valori scritti a mano sarebbero sostituiti: da confermare."),
  not_maskable: "Si può mascherare solo un campo di testo aggiunto a una scheda, con un solo valore.",
  masked_in_reference: "Un campo mascherato non può stare nei dati di riferimento.",
  unmasking: "I valori di questo campo non saranno più mascherati: da confermare.",
  follows_again: ({ consequences }) =>
    `Questa specializzazione seguirà di nuovo i diritti della scheda, da confermare: ${named(consequences)}`,
  mask_typed: "Scriva il valore intero, senza i punti.",
  rule_mismatch: "Questa regola non è adatta a questo tipo di campo.",
  limits_reversed: "Il massimo è più piccolo del minimo: nessun valore sarebbe accettato.",
  unknown_norm: "Questa norma non esiste.",
  norm_exists: ({ name }) => `La norma «${name}» esiste già: la scelga, o cambi il nome.`,
  norm_used: "Un campo usa questa norma: non si può eliminare.",
  pattern_syntax: ({ problem }) => `Regola scritta male: ${patternProblems[problem]}`,
  pattern_too_big: "Questa regola è troppo pesante da verificare. La scriva in modo più semplice.",
  example_refused: "L'esempio non rispetta la regola.",
  off_norm: ({ messages, example }) => `${sentence(named(messages))} Esempio: ${example}`,
  off_format: (refusal) => offFormat(refusal, formats),
  norm_too_slow: "Questa scheda ha troppi valori da verificare in una volta. Li salvi in più volte.",
  number_out_of_range: ({ min, max }) =>
    min === null
      ? `Al massimo ${number(max!)}.`
      : max === null
        ? `Almeno ${number(min)}.`
        : `Tra ${number(min)} e ${number(max)}.`,
  // Before a date, "il" would change with the day.
  date_out_of_range: ({ min, max }) =>
    [min && `Data minima: ${day(min)}.`, max && `Data massima: ${day(max)}.`]
      .filter(Boolean)
      .join(" "),

  already_linked: "Questo contatto è già collegato a questa azienda.",
  already_there: "Questo contatto ce l'ha già.",

  file_too_big: ({ megabytes }) => `Questo file è troppo grande: al massimo ${number(megabytes)} MB.`,
  file_too_heavy: "Questo file contiene troppi dati una volta aperto. Lo divida in più file.",
  file_empty: "Questo file è vuoto: serve una riga di titoli, poi almeno una riga.",
  file_protected: "Questo file è protetto da una password. Ne salvi una copia senza password.",
  file_unreadable: "Questo file non può essere letto. Lo salvi in .xlsx o .csv.",
  too_many_rows: ({ max }) => `Questo file ha troppe righe: al massimo ${number(max)}.`,
  too_many_columns: ({ max }) => `Questo file ha troppe colonne: al massimo ${number(max)}.`,
  cell_too_long: ({ row, max }) => `Una cella della riga ${number(row)} è troppo lunga: al massimo ${number(max)} caratteri.`,
  sheet_missing: ({ name, sheets }) => `Questo file non ha il foglio «${name}». Ha: ${list(sheets)}.`,
  no_space_for_file: "Non c'è più spazio sufficiente per questo file. Non è stato importato nulla.",
  import_exists: ({ name }) => `L'importazione «${name}» esiste già.`,
  object_not_filled: "Questo oggetto non può essere compilato da un'importazione.",
  object_gone: "L'oggetto che questa importazione compila non esiste più.",
  required_without_column: ({ fields }) => `Nessuna colonna compila ciò che è obbligatorio: ${quotedAll(fields)}.`,
  field_twice: ({ name }) => `Un'altra colonna va già in «${named(name)}».`,
  column_twice: ({ name }) => `La colonna «${name}» è presente due volte.`,
  fixed_gone: ({ name }) => `Il valore scelto per «${named(name)}» non esiste più: ne scelga un altro.`,
  preset_gone: "Il preset di questa importazione è stato eliminato: ne scelga un altro o «Nessun preset».",
  preset_not_offered: "Il suo profilo non propone questo preset: ne scelga un altro o «Nessun preset».",
  preset_value_gone: ({ preset, name }) => `Il preset «${named(preset)}» dà a «${named(name)}» un valore che non esiste più: corregga il preset, ne scelga un altro o «Nessun preset».`,
  no_column_used: "Indichi almeno dove va una colonna.",
  nothing_to_fill: "Non c'è alcun oggetto che possa compilare. Un'importazione compila gli oggetti creati in «Moduli».",
  found_by_nothing: "Indichi tramite quale campo trovare la scheda.",
  never_emptied: "Questo campo è obbligatorio: una cella vuota non può svuotarlo.",
  word_without_value: ({ word }) => `«${word}» va in un valore che non è più nell'elenco.`,
  fields_gone: ({ columns }) => `Queste colonne vanno in un campo che non esiste più: ${list(columns)}. Riveda la configurazione.`,
  columns_missing: ({ columns }) => `Non è stato importato nulla: al file manca ${list(columns)}.`,
  sender_gone: "La persona o la connessione che ha inviato questo file non ha più accesso all'azienda.",
  import_archived: "Questa importazione è stata rimossa.",
  import_running: "Questa importazione sta ancora elaborando un file. Attenda che finisca.",
  trial_running: "La prova non è finita.",
  import_changed: "La configurazione di questa importazione è cambiata da allora. La rilanci con il file.",
  nothing_to_import: "Questo file non creerebbe né modificherebbe alcuna scheda.",
  already_imported: "Questo file è già stato importato.",
  rows_gone: "Il contenuto di queste righe non è più conservato.",
  nothing_refused: "Nessuna riga è stata rifiutata.",
  not_imported_yet: "Importi prima questo file.",
  row_settled: "Qualcuno ha appena sistemato questa riga. Torni all'elenco dei rifiuti.",
  row_emptied: "Il contenuto di questa riga non è più conservato. Invii di nuovo il file, o abbandoni la riga.",
  choice_refused: ({ why }) => `Questa scelta non è possibile. ${why ?? ""}`,
  nothing_to_choose: "Nessuna riga è più da decidere.",
  none_looks_like_only_one: "Nessuna riga da decidere somiglia a una sola scheda attiva: scelga riga per riga.",
  choose_first: "Tutte le schede da creare o modificare sono da decidere: scelga prima per almeno una riga.",
  confirm_changed: ({ record }) => `La scheda${record ? ` «${record}»` : ""} è cambiata dopo questo file.`,
  column_not_used: ({ name }) => `Questa importazione non legge la colonna «${name}».`,
  masked_column_moved: ({ columns }) => `Il contenuto di questa colonna è mascherato: ${list(columns)}. Ora va in un campo che non lo è: solo la persona che ha inviato il file può sistemare queste righe.`,
  not_last_run: "Solo l'ultimo passaggio di un'importazione può essere annullato.",
  already_undone: "Questa importazione è già annullata.",
  nothing_to_undo: "Questa importazione non ha creato né modificato alcuna scheda.",

  nothing_to_export: "Non c'è nulla da esportare.",
  too_many_lines: ({ count, most }) => `${number(count)} righe: l'esportazione si ferma a ${number(most)}.`,
  export_running: "Un'altra esportazione è in corso. Attendi il suo file.",
  views_read: () => "Alcune connessioni leggono ciò che sta cambiando: non è stato salvato nulla.",
  setting_used: ({ used_by }) =>
    `Alcune impostazioni lo usano: ${used_by.map(({ labels }) => `«${named(labels)}»`).join(", ")}. Lo archivi, o le cambi prima.`,
  guard_key_format: "Chiave: minuscole senza accenti, cifre o trattini bassi.",
  guard_key_taken: ({ key }) => `La chiave «${key}» è già in uso.`,
  guard_exists: ({ name }) => `Il guard «${name}» esiste già per questo tipo di scheda.`,
  unknown_guard: "Questo guard non esiste per questo tipo di scheda.",
  unknown_record_type: "Questo tipo di scheda non esiste.",
  no_condition: "Aggiunga almeno una condizione.",
  too_many_conditions: ({ max }) => `Al massimo ${number(max)} condizioni.`,
  too_many_group_levels: ({ max }) => `Al massimo ${number(max)} livelli di gruppi.`,
  group_in_relation: "Le condizioni su un oggetto collegato formano un solo gruppo.",
  chained_relations: "Una condizione segue una sola relazione.",
  unknown_condition_group: ({ key }) => `Nessun gruppo di condizioni ha la chiave «${key}».`,
  unknown_information: ({ key }) => `L'informazione «${key}» non esiste.`,
  unknown_relation: ({ key }) => `La relazione «${key}» non esiste.`,
  unsuited_comparison: "Questo confronto non va con questa informazione.",
  value_needed: "Scelga un valore.",
  unsuited_value: "Valore da compilare o correggere.",
  unknown_list_value: ({ key }) => `Il valore «${key}» non esiste in questo elenco.`,
  no_other_record: "Questo guard non confronta con un'altra scheda.",
  other_record_needed: "Questo guard ha bisogno di un'altra scheda, che qui non esiste.",

  element_key_format: "Chiave: minuscole senza accenti, cifre o trattini bassi.",
  widget_key_taken: ({ key }) => `La chiave «${key}» è già in uso.`,
  unknown_component: ({ key }) => `Il componente «${key}» non esiste.`,
  unknown_widget: ({ key }) => `Il widget «${key}» non esiste.`,
  unknown_place: ({ key }) => `Questo componente non ha lo spazio «${key}».`,
  place_empty: "Questo spazio va riempito.",
  too_many_in_place: ({ max }) => `Al massimo ${number(max)} in questo spazio.`,
  unsuited_information: "Questo tipo di informazione non va in questo spazio.",
  unsuited_calculation: "Questo calcolo non va con questa informazione: una somma o una media richiede un numero.",
  unsuited_order: "Non si può ordinare in base a questa informazione.",
  unsuited_setting: "Questa impostazione non esiste per questo componente.",
  button_needed: "Scelga che cosa attiva il pulsante.",
  button_value_unsuited: "Questo valore non è adatto a questo campo dell'evento.",
  not_awaited: "Nulla attende più questo evento su questa scheda: nel frattempo è avanzata. Ricaricare la pagina.",
  button_value_refused: ({ name }) =>
    `«${named(name)}» non ha un valore che l'evento accetta. Corregga la scheda, o chieda a chi ha impostato questo pulsante.`,
  role_not_allowed: "Solo alcuni ruoli possono fare clic su questo pulsante.",
  steps_needed: "Scelga i passaggi.",
  step_count: ({ min, max }) => `Da ${number(min)} a ${number(max)} passaggi.`,
  object_kept: "È su una scheda: mantiene il suo oggetto.",
  widget_placed: ({ otherwise }) => named(otherwise) || "È su alcune schede. Lo tolga prima da lì.",
  confirmation_needed: "Prima bisogna confermare.",
  path_not_from_central: "In questa pagina tutto parte dalla scheda mostrata.",
  path_start_needed: "Scelga l'oggetto da cui parte il percorso.",
  path_too_long: ({ max }) => `Al massimo ${number(max)} relazioni.`,
  path_leads_elsewhere: "Questo percorso non porta all'oggetto del widget.",
  single_record_needed: "Questo widget mostra una sola scheda, e questo percorso può darne più di una.",
  report_is_table: "Questa pagina riceve solo report: widget «Tabella».",
  too_many_section_levels: ({ max }) => `Al massimo ${number(max)} livelli di sezioni.`,
  section_inside_itself: ({ key }) => `La sezione «${key}» non può stare dentro sé stessa.`,
  element_twice: ({ key }) => `La chiave «${key}» è usata due volte in questa pagina.`,
  too_many_elements: ({ max }) => `Al massimo ${number(max)} elementi in una pagina.`,
  tabs_or_content: "Una sezione ha delle schede o un contenuto, non entrambi.",
  unknown_container: ({ key }) =>
    `Nessuna sezione né linguetta di questa pagina ha la chiave «${key}».`,
  unsuited_container:
    "Una linguetta va in una sezione in linguette, una sezione sulla pagina, in una linguetta o in un'altra sezione, e il resto in una sezione senza linguette.",
  widget_kept_away: ({ otherwise }) => named(otherwise),
  unknown_supplied: ({ key }) => `Nessun modulo fornisce «${key}» a questa pagina.`,
  unknown_tab: ({ key }) => `La scheda «${key}» non esiste in questa pagina.`,
  unknown_step: ({ key }) => `Il passaggio «${key}» non esiste.`,
  no_central_record: "Questa pagina non mostra alcuna scheda: un guard non ha nulla da verificare qui.",
  page_key_taken: ({ key, name }) =>
    `La chiave «${key}» è già quella della pagina «${named(name)}». Cambi il nome in inglese.`,
  page_exists: ({ name }) => `Esiste già una pagina di questo modulo chiamata «${name}»: scelga un altro nome.`,
  unknown_menu_entry: "Questa voce non è più nel menu. Ne scelga un'altra.",
  menu_one_level: "Il menu ha un solo livello sotto il primo: scelga una voce del primo livello.",
  unknown_page: () => "Questa pagina non esiste più. Ne scelga un'altra.",
  page_lacks_object: ({ name }) => `La pagina «${named(name)}» mostra un elenco di schede che qui non esiste.`,
  widget_out_of_reach: ({ module }) =>
    module === "base"
      ? "Un widget usa il modulo di base: lo selezioni in «Ha bisogno di»."
      : `Un widget usa un altro modulo, con chiave «${module}»: lo selezioni in «Ha bisogno di».`,
  form_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `Il modulo con chiave «${by}» non dice di aver bisogno del modulo di base: lo selezioni nel suo «Ha bisogno di» o scelga un'altra forma.`
      : `Questa forma è del modulo con chiave «${module}»: lo selezioni in «Ha bisogno di» del modulo con chiave «${by}» o scelga un'altra forma.`,
  layout_format: ({ detail }) => `Questa parte della scheda è scritta male: ${detail}`,
  layout_changed: ({ by }) => `${by ?? "Qualcuno"} ha cambiato questa pagina nel frattempo. La ricarichi.`,
  widget_changed: ({ by }) => `${by ?? "Qualcuno"} ha cambiato un widget di questa pagina nel frattempo. La ricarichi.`,

  code_syntax: ({ line, message }) => `Riga ${number(line)}: questo codice non si legge (${message}).`,
  code_unknown_place: ({ line, place, places }) =>
    `Riga ${number(line)}: ${forms.unknownPlace(place, places)}`,
  code_import_unknown: ({ line, name }) => `Riga ${number(line)}: «${name}» non è un file di questa forma. Lo metta accanto: niente viene da internet.`,
  code_import_computed: ({ line }) => `Riga ${number(line)}: un import dà il nome del file, tra virgolette.`,
  code_circle: ({ line, name }) => `Riga ${number(line)}: «${name}» e questo file si importano a vicenda.`,
  code_draws_nothing: "Il codice non dà nessun disegno a «widget».",
  file_name: ({ name }) => `Questo nome di file non va: «${name}». Lettere senza accenti, cifre, e .ts, .js o .mjs alla fine.`,
  too_many_files: ({ max }) => `Al massimo ${number(max)} file per una forma.`,
  code_too_long: ({ max }) => `Il codice supera il limite: ${number(max / 1_048_576)} MB per tutti i file.`,
  form_key_taken: ({ key }) => `La chiave «${key}» è già usata da un'altra forma di questo modulo.`,
  form_changed: ({ by }) => `${by ?? "Qualcuno"} ha cambiato questa forma nel frattempo. La ricarichi.`,
  places_used: ({ widgets }) =>
    `Alcuni widget sono coinvolti: ${enumeration(widgets.map(({ labels }) => `«${named(labels)}»`))}.`,
  action_refused: ({ action }) => `Questa forma non ha il diritto di farlo: ${named(action)}.`,
  code_not_accepted: ({ name }) => `Il codice di «${named(name)}» non è accettato, o è appena cambiato. Lo rilegga.`,
  code_stopped: "Questo widget è fermo: il suo codice è cambiato da quando è stato accettato. Avvisi un amministratore.",

  address_unreadable: "Questo non è un indirizzo web.",
  address_not_public: "Questo indirizzo porta a una rete privata, o non esiste. Il CRM chiama solo siti pubblici.",
  body_not_written: ({ media }) => `Questo metodo si aspetta un contenuto «${media}», che il CRM non sa scrivere.`,
  access_not_known: ({ name }) => `Questo metodo chiede un accesso che il CRM non sa dare: ${name}.`,
  external_contract_unknown: "Questo contratto esterno non esiste, o non esiste più.",
  external_method_unknown: "Il contratto non ha questo metodo, o non lo ha più.",
  part_out_of_reach: ({ module }) =>
    `Questo elemento è ${module === "base" ? "nel modulo di base" : `nel modulo con chiave «${module}»`}, che non è spuntato in «Ha bisogno di».`,
  input_taken: ({ key }) => `La scheda ha già un campo «${key}». Cambi il nome in inglese.`,
  service_script_wrong: ({ line, column }) => `Script errato${line === null ? "" : `: errore alla riga ${number(line)}${column === null ? "" : `, colonna ${number(column)}`}`}.`,
  service_key_taken: ({ key }) => `La chiave «${key}» è già di un altro servizio di questo modulo.`,
  part_key_twice: ({ key }) => `La chiave «${key}» è usata due volte. Cambi il nome in inglese.`,
  too_many_parts: ({ max }) => `${number(max)} al massimo.`,
  unknown_input: ({ key }) => `Il servizio non riceve «${key}».`,
  unknown_output: ({ key }) => `Il servizio non conserva «${key}».`,
  unknown_service: "Questo servizio non esiste più.",
  context_missing: "Scelga prima su che cosa lavora il servizio.",
  context_unknown: "Ciò su cui lavora il servizio non esiste, o non esiste più.",
  service_changed: "Qualcuno ha appena modificato questo servizio",
  service_in_use: ({ used_by }) => `Questo servizio è usato da: ${uses(used_by)}.`,
  service_needed: ({ used_by }) => `Questo servizio non potrebbe più compilare ${uses(used_by)}.`,
  service_unsuited: "Per compilare una tabella, un servizio legge soltanto e riceve un solo testo.",
  service_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `Il modulo con chiave «${by}» non ha spuntato il modulo di base in «Ha bisogno di».`
      : `Il modulo con chiave «${by}» non ha spuntato quello con chiave «${module}» in «Ha bisogno di».`,
  unknown_fill_target: "Un servizio non può compilare questa tabella.",
  field_filled_twice: "Questo campo riceve già qualcosa.",
  storage_secret_unreadable: "Il CRM non riesce più a leggere il segreto di questo archivio: la sua chiave CRM_SECRET_KEY è cambiata. Rimetta la chiave precedente o inserisca di nuovo il segreto qui sotto.",
  storage_unexpected: "Si è verificato un errore sulla macchina del CRM. I dettagli sono nel registro del server.",
  service_silent: "Il servizio non risponde, o troppo lentamente.",
  service_not_public: "L'indirizzo del servizio non porta più a un sito pubblico.",
  service_key_missing: "In questo ambiente manca la chiave di accesso.",
  service_site_to_approve: ({ site }) => `Il sito ${site} non è ancora convalidato: non è partito nulla.`,
  service_key_refused: "Il servizio rifiuta la chiave di accesso.",
  service_refuses: ({ status }) => `Il servizio rifiuta la richiesta (codice ${status}).`,
  service_too_large: "Il servizio invia una risposta troppo grande.",
  service_unreadable: "Il servizio invia una risposta che queste impostazioni non sanno leggere.",
  service_script: ({ script, why, line, column }) => {
    const which = { parameters: "dei parametri", body: "del corpo", keep: "di ciò che si conserva" }[script];
    const at = line === null ? "" : ` (riga ${number(line)}${column === null ? "" : `, colonna ${number(column)}`})`;
    if (why === "data") return `Lo script ${which} non funziona con queste informazioni${at}.`;
    if (why === "too_heavy") return `Lo script ${which} richiede troppo tempo o spazio${at}.`;
    return `Lo script ${which} è errato${at}.`;
  },
  service_unfit: ({ faults }) => {
    if (faults.length === 0) return "Il CRM non ha potuto confrontare ciò che viene inviato con il contratto. Nulla è stato inviato.";
    const told = {
      missing: (field: string) => `«${field}» è obbligatorio, e lo script non lo dà.`,
      type: (field: string) => `«${field}» non è del tipo atteso.`,
      unknown: (field: string) => `«${field}» non esiste nel contratto.`,
      value: (field: string) => `«${field}» ha un valore che il contratto non accetta.`,
    };
    return faults.map(({ field, wrong }) => told[wrong](field || "il contenuto")).join(" ");
  },
  service_method_gone: ({ method }) => `Il contratto non ha più il metodo «${method}». Nulla è stato inviato.`,
  service_too_many_calls: "Troppe chiamate a servizi in poco tempo. Attenda un minuto.",
  rust_refused: ({ message }) => `«${named(message)}»`,
  rust_crashed: "Il servizio si è fermato durante il calcolo. Non è stato salvato nulla.",
  rust_too_long: ({ seconds }) => `Il servizio ha superato ${number(seconds)} secondi: è stato fermato.`,
  rust_too_much_memory: ({ mebibytes }) => `Il servizio ha superato ${number(mebibytes)} MB di memoria: è stato fermato.`,
  rust_answer_wrong: ({ field }) =>
    field ? `Il servizio non ha restituito «${named(field)}» come annunciato. Avvisi il suo sviluppatore.` : "Il servizio non ha risposto come annunciato. Avvisi il suo sviluppatore.",
  rust_values_too_big: "I valori dati al servizio sono troppo lunghi.",
  rust_file_missing: "Il file di questo servizio manca in questo CRM. Scelga di nuovo la sua versione per riprenderlo.",
  rust_file_asks: ({ what }) => `Questo file chiede di uscire dalla sua scatola (${what.join(", ")}). Un servizio del CRM si limita a calcolare.`,
  rust_service_to_choose: ({ services }) => `Questo pacchetto contiene più servizi: ${services.join(", ")}. Ne scelga uno.`,
  rust_service_gone: ({ service }) => `Questa versione non ha più il servizio «${service}».`,
  rust_change_used: ({ used_by }) => `Questa versione toglie ciò che è usato da ${uses(used_by)}. Lo tolga prima da lì.`,

  automation_key_taken: ({ key, name }) =>
    `La chiave «${key}» è già quella dell'automatismo «${named(name)}» di questo modulo.`,
  automation_exists: ({ name }) => `Questo modulo ha già un automatismo «${name}».`,
  automation_changed: ({ by }) => `${by ?? "Qualcuno"} ha appena modificato questo automatismo`,
  box_missing: "Aggiunga almeno una casella.",
  box_key_taken: ({ key }) => `La chiave «${key}» è già quella di un'altra casella.`,
  arrow_twice: "Una freccia parte già da questa casella in questo momento.",
  no_such_box: "Scelga la casella in cui andare.",
  box_out_of_reach: () => "Nessuna freccia porta a questa casella. La colleghi a un'altra, o la elimini.",
  return_without_limit: "Questa freccia torna indietro. Scelga quante volte al massimo, e che cosa viene dopo.",
  exit_returns: "Così si torna indietro senza fine. Scelga una casella che non vi ritorna.",
  box_done_after: ({ rank }) => `Questo valore viene dalla casella ${rank}, che si fa sempre dopo questa.`,

  // Each rule tells it in the words of the company.
  refused_by_rules: ({ rules }) => rules.map(({ message }) => named(message)).join(" "),
  refusal_rule_exists: ({ name }) => `Una regola si chiama già «${name}». Scelga un altro nome.`,
  unknown_refused_action: "Questo tipo di scheda non ha, o non ha più, quest'azione.",
  unknown_refused_field: "Questo tipo di scheda non ha, o non ha più, questo campo.",
  refusal_guard_missing: ({ name }) => `La regola «${named(name)}» usa un guard che non esiste.`,
  relation_type_exists: ({ name }) => `Questo modulo ha già un tipo di relazione «${name}» tra questi oggetti.`,
  relation_type_used: "Ci sono schede collegate con questo tipo, o ce ne sono state. Lo archivi, invece.",
  relation_objects_fixed: "Ci sono schede collegate con questo tipo, o ce ne sono state: i suoi oggetti non cambiano più.",
  relation_type_archived: "Questo tipo di relazione è archiviato: non se ne aggiungono più.",
  several_relations: ({ count }) =>
    `Impossibile: ${plural(count, "scheda ne ha", "schede ne hanno")} diverse.`,
  relation_out_of_reach: ({ module }) =>
    `Questo tipo di relazione usa un oggetto del modulo «${module}», che il suo modulo non ha spuntato in «Ha bisogno di».`,
  relation_guard_missing: ({ name }) =>
    `Il tipo di relazione «${named(name)}» usa un guard che non esiste.`,
  middle_not_own: "Solo un oggetto di un modulo può stare al centro.",
  nothing_in_the_middle: "Questo tipo di relazione non ha un oggetto al centro.",
  relation_off_guard: ({ guard }) => `Questa scheda non soddisfa «${named(guard)}».`,
  already_related: "Questa scheda ha già l'unica relazione possibile di questo tipo.",
  other_already_related: "L'altra scheda ha già l'unica relazione possibile di questo tipo.",
  same_relation: "Queste due schede sono già collegate così.",
  related_to_itself: "Una scheda non si collega a sé stessa.",
  related_record_archived: "Una delle due schede è archiviata: la relazione non cambia più.",
  workflow_key_taken: ({ key, name }) =>
    `La chiave «${key}» è già quella del workflow «${named(name)}» di questo modulo.`,
  workflow_exists: ({ name }) => `Questo modulo ha già un workflow «${name}».`,
  date_rule_changed: ({ by }) => `${by ?? "Qualcuno"} ha appena modificato questa data. Ricarichi la pagina.`,
  unknown_date: "Questo campo data non esiste, o non esiste più, per questo tipo di scheda.",
  invalid_time: "Inserisca un'ora, come 08:00.",
  no_address_there: "Nessuna azienda è collegata in questo modo a questo tipo di scheda.",
  date_out_of_reach: ({ module }) =>
    `Questo modulo non dice di aver bisogno del modulo «${module}», che apporta queste schede.`,
  unknown_event_field: "L'evento non ha questo campo.",
  date_value_unsuited: "Questa informazione non è adatta a questo campo dell'evento.",
  unknown_timezone: "Questo fuso orario non esiste.",
  workflow_changed: ({ by }) => `${by ?? "Qualcuno"} ha appena modificato questo workflow`,
  start_missing: "Aggiunga almeno un avvio.",
  step_missing: "Aggiunga almeno una fase.",
  step_key_taken: ({ key }) => `La chiave «${key}» è già quella di un'altra fase.`,
  first_step: "Il workflow comincia qui: questa fase non si può eliminare.",
  unknown_line: ({ key }) =>
    `Niente ha qui la chiave «${key}». Usi una chiave che è stata letta, o la lasci vuota per aggiungere qualcosa.`,
  trigger_missing: "Scelga ciò che porta a questa fase.",
  condition_missing: "Scelga un guard: senza, i casi seguenti non verrebbero mai provati.",
  button_of_page: "Un pulsante non si imposta più in un workflow: collocare nella pagina un widget «Pulsante» che attivi l'evento atteso.",
  no_such_step: "Scelga la fase in cui andare.",
  step_out_of_reach: ({ name }) => `Non si può mai arrivare alla fase «${named(name)}».`,
  change_of_nothing: "Solo una modifica della scheda stessa può precisare un campo.",
  same_value: "Scelga un altro valore: non cambierebbe nulla.",
  unknown_event: "Questo evento non esiste per questo oggetto. Ne scelga un altro.",
  asked_twice: "Il pulsante chiede già questo campo.",
  unknown_field: "Questo oggetto non ha questo campo. Forse è stato eliminato.",
  workflow_out_of_reach: ({ module }) =>
    module === "base"
      ? "Questo modulo non ha spuntato il modulo di base in «Ha bisogno di»."
      : `Questo modulo non ha spuntato quello con chiave «${module}» in «Ha bisogno di».`,
  step_changed: ({ step }) =>
    step
      ? `La scheda ha cambiato fase nel frattempo. Ora è alla fase «${named(step)}».`
      : "La scheda ha cambiato fase nel frattempo. Ecco a che punto è.",
  condition_unmet: ({ otherwise }) =>
    otherwise ? sentence(named(otherwise)) : "Nessun caso è soddisfatto: la scheda resta alla sua fase.",
  record_not_counted: "Questo workflow non attende nessuna scheda di questo oggetto.",
  records_to_settle: () => "Guardi prima che cosa diventano le schede, e scelga.",
  nothing_to_force: "La condizione è soddisfatta: non c'è nulla da forzare.",
  newer_version: ({ version }) => `Nel frattempo questo workflow è passato alla versione ${version}. Controlli la nuova fase, poi riprovi.`,
  latest_version: "Questa scheda segue già l'ultima versione.",
  followed_archived: "Questa scheda è archiviata: non avanza più. La ripristini prima.",
  action_key_taken: ({ key }) => `La chiave «${key}» è già quella di un'altra azione.`,
  service_changed_since: ({ name }) => `«${named(name)}» non va più bene per un servizio in Rust che chiama: manca un valore, o legge un risultato che il servizio non restituisce più.`,
  made_after: ({ step, moment, rank }) => {
    const where = workflows.momentOf[moment](named(step));
    return `Questo valore viene dall'azione ${rank} ${where}, che si esegue dopo questa. La metta prima.`;
  },
  after_expiration: "La fase scade prima: indichi un tempo più breve o tolga questa azione.",
  normal_after_expiration: "La fase scade prima: indichi una durata normale più breve.",
  never_late: "Il workflow termina in questa fase: nessuna scheda vi è mai in ritardo.",
  nothing_later: "Questa fase termina il workflow: lì non si può fare nulla più tardi. Tolga questa azione o aggiunga qualcosa che possa accadere nella fase.",
  unknown_source: "Questo valore viene da qualcosa che non esiste qui. Ne scelga un altro.",
  unsuited_source: "Questa fonte non è adatta a questo campo.",
  unsuited_look: "Questa presentazione non va con questa informazione.",
  follows_several: ({ link, instead }) =>
    `«${named(link)}» può portare a più schede: non si saprebbe quale seguire. ` +
    (instead.length > 0
      ? `Scelga piuttosto ${enumeration(instead.map((one) => `«${named(one)}»`))}, che porta a una sola.`
      : "Aggiunga a questo tipo di scheda un campo «Collegamento» verso una sola scheda, poi lo scelga."),
  follows_another: "Questo collegamento porta a un altro tipo di scheda rispetto a quello da seguire.",
  not_single: ({ name }) => `Due schede possono avere lo stesso valore in «${named(name)}»: non si saprebbe quale far avanzare.`,
  unlike_fields: "Questi due campi non sono dello stesso tipo.",
  no_fixed_record: "Un'impostazione non indica mai una scheda o una persona precisa. Scelga da dove viene.",
  nobody_there:
    "Questo campo riceve la persona che fa il passaggio. Nessuno l'ha fatto, e questo campo è obbligatorio.",
  nobody_free: "Nessuno è libero nel team, e questo campo è obbligatorio.",
  too_many_days: ({ max }) => `Al massimo ${number(max)} giorni.`,
  action_failed: (details) =>
    actionFailed(details, {
      passage: (step) => `Il passaggio a «${step}» non è riuscito.`,
      notMade: (object, name) =>
        name ? `La scheda «${name}» (${object}) non è stata creata.` : `La scheda (${object}) non è stata creata.`,
      failed: (rank, service) => `L'azione ${rank}, «${service}», non è riuscita.`,
      field: (field, why) => `Campo «${field}»: ${why}`,
      nothingKept: "Non è stato salvato nulla.",
    }),
  webhook_name_taken: "Un servizio webhook ha già questo nome.",
  contract_address: "Scriva un indirizzo web completo, che inizi con https://, senza password.",
  contract_not_public: "Questo indirizzo non porta a un sito pubblico.",
  contract_silent: "Il sito non risponde a questo indirizzo, o troppo lentamente.",
  contract_refused: ({ status }) =>
    status === 404 ? "Non c'è nulla a questo indirizzo." : `Il sito rifiuta di dare il contratto (codice ${status}).`,
  contract_too_large: ({ max }) => `Questo contratto è troppo grande: al massimo ${number(max / 1_048_576)} MB.`,
  contract_unreadable: ({ line, column }) =>
    line === null
      ? "Questo contratto è illeggibile: non è né JSON né YAML."
      : `Questo contratto è illeggibile: errore alla riga ${number(line)}${column === null ? "" : `, colonna ${number(column)}`}.`,
  contract_too_complex: "Questo contratto è troppo complesso per essere letto.",
  contract_version: ({ found }) =>
    found === null
      ? "Questo non è un contratto OpenAPI. Serve un contratto OpenAPI 3.1."
      : `Questo contratto è in versione ${found}. Serve un contratto OpenAPI 3.1.`,
  contract_without_webhook: "Questo contratto non descrive alcun webhook.",
  calls_version: ({ found }) =>
    found === null
      ? "Questo non è un contratto OpenAPI. Serve un contratto OpenAPI 3.0 o 3.1."
      : `Questo contratto è in versione ${found}. Serve un contratto OpenAPI 3.0 o 3.1.`,
  contract_without_method: "Questo non è un contratto OpenAPI utilizzabile: non descrive alcun metodo da chiamare.",
  contract_without_site: "Questo contratto non nomina alcun sito che il CRM possa chiamare. Serve un indirizzo completo, in https.",
  script_object_unknown: ({ object }) => `Lo script legge una scheda dell'oggetto «${object}», che non esiste.`,
  script_object_out_of_reach: ({ object, module }) =>
    `Lo script legge una scheda dell'oggetto «${object}», ma questo modulo non ha spuntato ${module === "base" ? "il modulo di base" : `quello con chiave «${module}»`} in «Ha bisogno di».`,
  category_exists: ({ name }) => `C'è già una categoria chiamata «${name}».`,
  unknown_category: "Questa categoria non esiste più. Ne scelga un'altra.",
  external_contract_name_taken: "Un contratto con questo nome è già in questo modulo.",
  external_contract_changed: "Qualcuno ha salvato questo contratto nel frattempo.",
  site_unknown: "Scelga uno dei siti del contratto.",
  site_to_choose: ({ sites }) => `Dica quale di questi siti chiamare: ${sites.join(", ")}.`,
  contract_part_missing: ({ part }) => `Questo contratto rimanda a una parte introvabile: ${part}.`,
  contract_too_scattered: ({ max }) => `Questo contratto rimanda a troppi file: al massimo ${number(max)}.`,
  unknown_contract: "Questo contratto non è più in «Contratti in entrata».",
  unknown_method: ({ name }) => `Il contratto non ha alcun metodo «${name}».`,
  identifier_script: ({ method, line, column }) =>
    `L'identificativo di ${method} ha un'espressione errata${line === null ? "" : `: errore alla riga ${number(line)}${column === null ? "" : `, colonna ${number(column)}`}`}.`,
  identifier_changes: ({ method }) =>
    `L'identificativo di ${method} cambierebbe a ogni messaggio: legge l'ora, un valore casuale o un campo proprio di ogni messaggio.`,
  unknown_model: "Un contrassegno GDPR è su una proprietà che il contratto non ha.",
  contract_not_read: "Legga prima il contratto di questo indirizzo.",
  contract_name_taken: "Un contratto con questo nome è già in «Contratti in entrata».",
  contract_used: ({ used_by }) => `Questo contratto è usato da ${uses(used_by)}.`,
  webhook_method_used: ({ method, used_by }) => `Il metodo ${method} è usato da ${uses(used_by)}. Lo tolga prima da lì.`,
  transaction_exists: ({ module }) => `Questo metodo ha già una transazione${module ? `, nel modulo «${named(module)}»` : ""}.`,
  transaction_changed: ({ by }) => `${by ?? "Qualcuno"} ha appena modificato questa transazione. Ricarichi la pagina.`,
  transaction_method: "Nessun servizio espone questo metodo.",
  transaction_without_step: "Aggiunga almeno una fase.",
  transaction_too_long: ({ max }) => `Troppe fasi: ${number(max)} al massimo.`,
  transaction_table: "Scelga una tabella di questo modulo.",
  transaction_parent: ({ object }) => `Prima serve una fase che salvi la scheda «${named(object)}».`,
  transaction_message: "Questo testo non è un messaggio: serve un oggetto JSON, tra parentesi graffe.",
  transaction_message_too_large: ({ max }) => `Questo messaggio è troppo grande: al massimo ${number(max / 1_048_576)} MB.`,
  transaction_message_other: ({ method }) => `Questo messaggio è di un altro metodo: «${method}».`,
  transaction_missing: "Possono mancare solo le righe di una tabella collegata: scelga una tabella collegata, oppure le tenga.",
  transaction_key: "Questo campo non può fare da chiave. Scelga un campo con un solo valore, che esista ancora.",
  transaction_script: ({ line, column }) => `Script errato${line === null ? "" : `: errore alla riga ${number(line)}${column === null ? "" : `, colonna ${number(column)}`}`}.`,
  transaction_reads: ({ name }) => `Lo script legge «${name}», che qui non esiste. Può leggere event e le fasi precedenti.`,
  webhook_service_used: ({ used_by }) => `Questo servizio è usato da ${uses(used_by)}. Lo tolga prima da lì.`,
  webhook_versions_full: ({ max }) => `Un servizio ha al massimo ${number(max)} versioni. Elimini prima la più vecchia.`,
  webhook_last_version: "È l'unica versione di questo servizio. Elimini piuttosto il servizio.",
  webhook_sender_missing: ({ methods }) => `La chiave della transazione di questi metodi non dice chi invia: ${list(methods)}. Indichi se il mittente deve essere aggiunto.`,
  webhook_same_contract: "Questo contratto è lo stesso della versione attuale.",
  transactions_to_review: ({ transactions }) => `Transazioni da rivedere prima di terminare: ${uses(transactions)}.`,
  webhook_service_changed: "Qualcuno ha appena cambiato questo servizio. Ricarichi la pagina.",
  sender_format: ({ max }) =>
    `Questa chiave può avere lettere minuscole senza accenti, cifre e trattini: al massimo ${number(max)} caratteri.`,
  sender_taken: "Un altro servizio ha questo mittente, o l'ha avuto. Ne scelga un altro.",
  retention_days: ({ min, max }) => `Tra ${number(min)} e ${number(max)} giorni. Un messaggio non è mai conservato per sempre.`,
  retention_too_long: ({ max }) => `${plural(max, "giorno", "giorni")} al massimo: è il limite dell'azienda.`,
  retention_too_long_for: ({ service, max }) => `Il servizio ${service} conserva i suoi messaggi più a lungo del limite dell'azienda, ${plural(max, "giorno", "giorni")}.`,
  retention_confirm: ({ messages: { count } }) => `Questa modifica riguarda ${plural(count, "messaggio già ricevuto", "messaggi già ricevuti")}.`,
  retention_above: ({ services }) => `Questi servizi conservano i messaggi più a lungo: ${services.map(({ name }) => name).join(", ")}.`,
  header_format: "Non è un nome di intestazione: lettere, cifre e trattini, senza spazi.",
  secret_too_short: ({ min }) => `Troppo corto: almeno ${number(min)} caratteri.`,
  only_in_automations: "Solo un automatismo può attendere. In un workflow, usi il termine di una freccia.",
  unknown_automation: "Questo automatismo non esiste più. Ne scelga un altro.",
  automation_loop: ({ automation, with: others }) =>
    others.length > 0
      ? `L'automatismo «${named(automation)}» e ${enumeration(others.map((one) => `«${named(one)}»`))} si riavviano a vicenda senza fine: è stato fermato prima di ripartire. Aggiunga una condizione all'avvio di uno di essi.`
      : `L'automatismo «${named(automation)}» si riavvia da solo senza fine: è stato fermato prima di ripartire. Aggiunga una condizione al suo avvio.`,
  box_failed: ({ service, on, why }) =>
    [
      `«${named(service)}» non è riuscito.`,
      on ? `Campo «${named(on)}»: ${why}` : why,
      "Nulla è previsto in questo caso: l'automatismo si è fermato lì.",
    ].join(" "),
  service_result_unknown: "Il CRM si è fermato o non ha avuto risposta durante la chiamata: non si sa se il servizio abbia agito. Verifichi presso il servizio.",
  run_ended: "Questo automatismo non è più in corso.",
  several_records: "Più schede corrispondono. Non è stato scritto nulla.",
  run_archived: "La scheda è archiviata: l'automatismo si è fermato.",
  workflow_loop: ({ to, with: others = [] }) =>
    others.length > 0
      ? `Questo workflow e ${enumeration(others.map((one) => `«${named(one)}»`))} si riavviano a vicenda senza fine: è stato fermato prima di tornare alla fase «${named(to)}». Aggiunga una condizione all'avvio o alle azioni di uno di essi.`
      : `Il workflow si riavvia da solo senza fine: è stato fermato prima di tornare alla fase «${named(to)}». Aggiunga una condizione al suo avvio o alle sue azioni.`,

  preset_exists: ({ name }) => `Il preset «${name}» esiste già per questo oggetto.`,
  unknown_preset_object: "Questo oggetto non può avere preset.",
  unknown_preset: "Questo preset non esiste più. Ricarichi la pagina.",
  unsuited_preset_source: "Questa fonte non è adatta a questo campo.",
  several_default_presets: "Un solo preset predefinito per ogni oggetto.",

  // The public forms.
  public_form_changed: ({ by }) => `${by ?? "Qualcuno"} ha modificato questo modulo nel frattempo. Ricarichi la pagina.`,
  public_form_key_taken: ({ key }) => `Un altro modulo ha già la chiave «${key}». Cambi il suo nome in inglese.`,
  records_out_of_reach: () => "Questo modulo non indica di aver bisogno di quello di queste schede.",
  field_not_asked: "Questo campo non esiste o non si può chiedere a un visitatore.",
  field_repeated: "Questo campo è già chiesto o già compilato automaticamente.",
  nothing_asked: "Un modulo pubblico pone almeno una domanda.",
  unknown_duplicate_rule: "Queste schede non hanno questa regola di duplicato esatta.",
  site_format: "È atteso l'indirizzo di un sito, senza pagina: https://www.example.com",
  page_format: "È atteso l'indirizzo di una pagina: https://www.example.com/grazie",
};

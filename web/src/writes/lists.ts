/**
 * The calls of the screens that change something without an action told by the server, in each file.
 * `writes.test.ts` refuses any other: see « Boutons et actions » in the README.
 */
type Calls = Record<string, string[]>;

/** They change neither data nor settings: to propose, to try, or to arrange what is looked at. */
export const SCREEN_ONLY: Calls = {
  "core/Emails.tsx": ['POST "/emails/preview"'],
  "modules/schemas/objects/EditableDiagram.tsx": ['POST "/schemas/translation"'],
  "modules/schemas/objects/proposals.ts": ['POST "/schemas/translation"'],
  "modules/schemas/objects/queries.ts": [
    "PUT `/schemas/layouts/${object}`",
    "DELETE `/schemas/layouts/${object}`",
  ],
  "modules/schemas/objects/useTry.ts": ['POST "/schemas/norms/try"'],
  "modules/services/contracts/ContractPage.tsx": ["POST `${contractAddress(contract.id)}/read`"],
  "modules/services/contracts/Reading.tsx": ["POST `${CONTRACTS}/read`"],
  "modules/services/queries.ts": ["POST `${fillAddress(target)}/search`"],
  "modules/transactions/TransactionPage.tsx": ["POST `${TRANSACTIONS}/${module.key}/trial`"],
  "modules/webhooks/Identifier.tsx": ["POST `/webhooks/services/${service}/identifier`"],
  "modules/webhooks/ServicePage.tsx": ['POST "/webhooks/read"'],
  "modules/widgets/forms/queries.ts": ["POST `${FORMS}/preview`"],
  "modules/workflows/Example.tsx": [
    "POST `${WORKFLOWS}/compose/${encodeURIComponent(object)}/${id}`",
  ],
};

/**
 * Only for people, never for a program with a key: to sign in, members and their rights, keys and
 * other secrets, test environments, closing or giving up changes, production, and the site.
 */
export const PEOPLE_ONLY: Calls = {
  "core/AccountForm.tsx": ["POST path"],
  "core/Administration.tsx": ['PUT "/auth/site/settings"'],
  "core/ApiAccess.tsx": [
    "PUT `/access-profiles/${profile.id}`",
    'POST "/access-profiles"',
    "DELETE `/access-profiles/${profile.id}${query}`",
  ],
  // A key must not raise its own limit.
  "core/ApiLimitForm.tsx": ['PUT "/connections/limit"'],
  "core/Backups.tsx": ["POST path"],
  "core/Batch.tsx": ["DELETE BATCH", "DELETE BATCH", "POST `${BATCH}/close`"],
  "core/Connections.tsx": ["DELETE `/connections/${connection.id}`", 'POST "/connections"'],
  "core/CreateCode.tsx": ['POST "/auth/code/prepare"', 'POST "/auth/code/activate"'],
  "core/CustomerAdmins.tsx": [
    "DELETE `/auth/customers/${customer.id}/invitations/${invitation.id}`",
    "POST `/auth/customers/${customer.id}/invitations/${invitation.id}/renew`",
    "POST `/auth/customers/${customer.id}/invitations`",
    "DELETE `/auth/customers/${customer.id}/admins/${admin.id}`",
  ],
  "core/CustomerPage.tsx": ["PUT `/auth/customers/${customer.id}/resources`"],
  // They go with links that open accesses.
  "core/Emails.tsx": [
    "PUT address",
    "DELETE address",
    'POST "/emails/trial"',
    'PUT "/emails/look"',
  ],
  "core/EntranceRules.tsx": ['PUT "/entrance"'],
  "core/EnvironmentPage.tsx": ["DELETE `/environments/${copy.id}`", 'POST "/environments"'],
  "core/Environments.tsx": [
    "POST `/environments/${copy.id}/retry`",
    "DELETE `/environments/${copy.id}`",
    'POST "/environments/repository/check"',
    'PUT "/environments/repository"',
    'POST "/environments/repository/branches"',
  ],
  "core/ForgottenPassword.tsx": [
    'POST "/auth/password/forgotten"',
    'POST "/auth/password/reset/preview"',
    'POST "/auth/password/reset"',
    'POST "/auth/login"',
  ],
  "core/Invitation.tsx": ["POST `${path}/preview`", "POST path"],
  "core/LanguageChoice.tsx": ['PUT "/auth/culture"'],
  "core/LostCodes.tsx": ['POST "/auth/codes/remove"'],
  "core/Mailer.tsx": [
    "PUT PATH",
    "POST `${PATH}/trial`",
    "DELETE PATH",
    "POST `${PATH}/unsent/retry`",
  ],
  "core/Members.tsx": [
    "DELETE `/users/invitations/${invitation.id}`",
    "POST `/users/invitations/${invitation.id}/renew`",
    "POST `/users/${member.id}/restore`",
    'POST "/users/invitations"',
    "PUT `/users/${member.id}`",
    "DELETE `/users/${member.id}${query}`",
  ],
  "core/MySignIn.tsx": ['POST "/auth/code/withdraw"'],
  "core/NewCustomer.tsx": ['POST "/auth/customers"'],
  "core/NewTenant.tsx": ['POST "/auth/tenants"'],
  "core/NightlyBackups.tsx": ["PUT PATH", "PUT STORAGE", "DELETE STORAGE"],
  "core/Profiles.tsx": [
    "PUT `/profiles/${made.current}`",
    'POST "/profiles"',
    "PUT `/presets/profiles/${made.current}`",
    "DELETE `/profiles/${profile.id}${query}`",
  ],
  "core/ProviderByEmail.tsx": ['POST "/auth/oidc/find"'],
  "core/ProviderForm.tsx": [
    'POST "/oidc-providers"',
    "PUT `/oidc-providers/${provider.id}`",
    "PUT `/oidc-providers/${id}`",
  ],
  "core/Providers.tsx": ["PUT `/oidc-providers/${id}`"],
  "core/Roles.tsx": [
    "PUT `/roles/${role.id}`",
    'POST "/roles"',
    "DELETE `/roles/${role.id}${query}`",
  ],
  "core/ServerForm.tsx": [
    'POST "/auth/servers/test"',
    "POST `/auth/servers/${known!.id}/test`",
    "PUT `/auth/servers/${known.id}`",
    'POST "/auth/servers"',
  ],
  "core/ServerPage.tsx": ["DELETE `/auth/servers/${server.id}`"],
  "core/SignIn.tsx": ['POST "/auth/login"'],
  "core/SignOutButton.tsx": ['POST "/auth/logout"'],
  "core/TenantList.tsx": ["POST `/auth/customers/${customer.id}/tenants/${tenant.id}/access`"],
  "core/Translation.tsx": ["PUT PATH", "DELETE PATH"],
  "core/UnfinishedTenant.tsx": ["POST `${path}/retry`", "DELETE path"],
  "core/Update.tsx": ['POST "/environments/version"'],
  "core/UpdatePage.tsx": ["POST address"],
  "core/oidc.tsx": [
    'POST "/auth/oidc/start"',
    "POST `/oidc-providers/${id}/test`",
    'POST "/auth/oidc/return"',
    'POST "/auth/oidc/finish"',
    'POST "/auth/oidc/claim"',
  ],
  "core/relay.tsx": ['POST "/auth/handoff"', 'POST "/auth/handoff/open"'],
  "modules/services/ServicePage.tsx": [
    "PUT `${serviceAddress(saved.id)}/key`",
    "PUT `${serviceAddress(service!.id)}/key`",
  ],
  "modules/webhooks/Receiver.tsx": ["PUT `/webhooks/services/${id}/secret`"],
};

/**
 * Not yet told by the server. Nothing is added here: what is new follows the rule. Once one
 * follows it, take it out and lower `WAITING_COUNT`.
 */
export const WAITING_COUNT = 112;
export const WAITING: Calls = {
  "core/Batch.tsx": ["POST BATCH"],
  "core/FailedReactions.tsx": ["POST `/events/failures/${failure.id}/retry`"],
  "core/LanguageSettings.tsx": ['PUT "/tenant/cultures"'],
  "core/Teams.tsx": ["PUT `/teams/${team.id}`", 'POST "/teams"', "DELETE `/teams/${team.id}`"],
  "core/TenantSettings.tsx": ['PUT "/tenant"'],
  "core/TimezoneSettings.tsx": ['PUT "/tenant/timezone"'],
  "modules/accounts/Addresses.tsx": [
    "PUT `/accounts/${accountId}/addresses/${address.id}`",
    "POST `/accounts/${accountId}/addresses`",
    "DELETE `/accounts/${accountId}/addresses/${address.id}`",
  ],
  "modules/accounts/NewAccount.tsx": ['POST "/accounts"'],
  "modules/buttons/press.ts": ["POST `/widgets/screens/${screen}/press/${widget}${query}`"],
  "modules/contacts/NewContact.tsx": ['POST "/contacts"'],
  "modules/contacts/Reach.tsx": [
    "PUT `${url}/${reach.id}`",
    "POST url",
    "DELETE `/contacts/${contactId}/${channel.name}/${reach.id}`",
  ],
  "modules/contacts/queries.ts": [
    "POST path(contactId)",
    "PUT path(contactId, account_id)",
    "DELETE path(contactId, accountId)",
  ],
  "modules/events/DateRules.tsx": [
    "POST `/agenda/events/${event.key}/rules`",
    "PUT `/agenda/rules/${rule.id}`",
    "DELETE `/agenda/rules/${rule.id}`",
  ],
  "modules/events/EventPage.tsx": ["POST EVENTS_API", "PUT url", "DELETE url"],
  "modules/guards/GuardsPage.tsx": [
    'POST "/guards"',
    "PUT `/guards/${guard.id}`",
    "DELETE `/guards/${guard.id}`",
  ],
  "modules/linked/LinkedRows.tsx": [
    "PUT `${address}/${line.id}`",
    "POST address",
    "DELETE `${address}/${line.id}`",
  ],
  "modules/own/Delivered.tsx": ["POST `${apiOf(kind)}/${id}/delivered`"],
  "modules/own/NewOwn.tsx": ["POST apiOf(kind)"],
  "modules/presets/PresetsPage.tsx": [
    'POST "/presets"',
    "PUT `/presets/${preset.id}`",
    "DELETE `/presets/${preset.id}`",
  ],
  "modules/records/queries.ts": [
    "PUT `${apiOf(kind)}/${id}`",
    'POST `${apiOf(kind)}/${id}/${archived ? "archive" : "restore"}`',
  ],
  "modules/schemas/objects/Archives.tsx": ["POST `${address}/restore`"],
  "modules/schemas/objects/EditableDiagram.tsx": [
    "PUT `/schemas/lists/${list.key}`",
    "PUT `/schemas/modules/${object.module}/objects/${object.key}`",
    "PUT `/schemas/modules/${module}/linked_tables/${object}/${key}`",
    "PUT `/schemas/${field.schema_id}/fields/${field.id}`",
    "PUT `/schemas/tables/${table.target}`",
    "POST `/schemas/${id}/fields`",
  ],
  "modules/schemas/objects/FieldGrid.tsx": [
    "PUT url",
    "PUT `/schemas/${field.schema_id}/order`",
    "POST `${url}/${to}`",
    "DELETE url",
    "PUT `/schemas/tables/${table.target}`",
    "POST `/schemas/${id}/fields`",
    "PUT `/schemas/${id}/order`",
  ],
  "modules/schemas/objects/LinkGrid.tsx": ["PUT `/schemas/${schema_id}/fields/${id}`"],
  "modules/schemas/objects/ListGrid.tsx": [
    "DELETE url",
    "PUT url",
    "PUT `${list}/order`",
    "POST `${url}/archive`",
    "POST `${url}/restore`",
    "POST list",
    "PUT `${list}/order`",
    "POST `${list}/${known.id}/restore`",
  ],
  "modules/schemas/objects/NormGrid.tsx": ["PUT url", "DELETE url", 'POST "/schemas/norms"'],
  "modules/schemas/objects/References.tsx": [
    "PUT `${address}/${one.id}`",
    "POST address",
    "DELETE `${address}/${one!.id}`",
  ],
  "modules/schemas/objects/Removal.tsx": ["DELETE address"],
  "modules/services/FillGroup.tsx": ["PUT fillAddress(target)", "DELETE fillAddress(target)"],
  "modules/services/ServicePage.tsx": [
    "PUT `${serviceAddress(service.id)}?${new URLSearchParams({ version })}`",
    "POST SERVICES",
    "DELETE serviceAddress(service!.id)",
    "PUT `${serviceAddress(service!.id)}/live`",
    "POST `${serviceAddress(service.id)}/try`",
    "POST `${SERVICES}/try`",
  ],
  "modules/transactions/TransactionPage.tsx": [
    "PUT `${TRANSACTIONS}/${module.key}/${transaction.id}`",
    "POST `${TRANSACTIONS}/${module.key}`",
    "DELETE `${TRANSACTIONS}/${module.key}/${transaction!.id}`",
  ],
  "modules/webhooks/ServicePage.tsx": [
    "PUT `/webhooks/services/${service.id}`",
    'POST "/webhooks/services"',
    "DELETE `/webhooks/services/${id}`",
  ],
  "modules/webhooks/Webhooks.tsx": ["DELETE `/webhooks/contracts/${contract.id}`"],
  "modules/webhooks/queries.ts": ['POST "/webhooks/contracts"'],
  "modules/widgets/arrange/ArrangePage.tsx": [
    "PUT layoutPath(screen.key)",
    "PUT `/widgets/pages/${module}/${key}`",
    "DELETE `${layoutPath(screen.key)}?${query}`",
  ],
  "modules/widgets/arrange/PageGrid.tsx": ["DELETE `/widgets/pages/${page.module}/${page.key}`"],
  "modules/widgets/build/Delivered.tsx": ["POST `${address}?${new URLSearchParams({ version })}`"],
  "modules/widgets/build/WidgetEditor.tsx": [
    "PUT `/widgets/${widget.id}?${new URLSearchParams({ version })}`",
    'POST "/widgets"',
    "DELETE `/widgets/${widget.id}`",
  ],
  "modules/widgets/forms/FormDrawing.tsx": [
    "POST `/widgets/forms/${widget.form}/call`",
    "POST `/widgets/forms/${widget.form}/action`",
  ],
  "modules/widgets/forms/FormPage.tsx": [
    "PUT `${formAddress(form.id)}?${new URLSearchParams({ version })}`",
    'POST "/widgets/forms"',
    "DELETE formAddress(form!.id)",
  ],
  "modules/widgets/forms/FormTry.tsx": ["POST address"],
  "modules/widgets/pages/PagesPage.tsx": [
    "PUT `/widgets/pages/${page.module}/${page.key}`",
    "POST `/widgets/pages/${module.key}`",
  ],
  "modules/workflows/WorkflowPage.tsx": [
    "PUT addressOf(workflow)",
    "POST `${WORKFLOWS}/${module.key}`",
    "DELETE addressOf(workflow!)",
  ],
  "modules/workflows/adding.ts": ["POST `/workflows/instances/${place.workflow}/records`"],
  "modules/workflows/automations/AutomationPage.tsx": [
    "PUT addressOf(automation)",
    "POST `${AUTOMATIONS}/${module.key}`",
    "DELETE addressOf(automation!)",
  ],
  "modules/workflows/automations/queries.ts": ["POST `${WORKFLOWS}/automation-runs/${run}/stop`"],
  "modules/workflows/queries.ts": [
    "POST `${WORKFLOWS}/failures/${failure}/retry`",
    "POST `${WORKFLOWS}/calls/${call}/retry`",
    "POST `${WORKFLOWS}/instances/${id}/${how}`",
  ],
};

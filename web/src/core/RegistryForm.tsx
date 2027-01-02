import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useParams } from "react-router";
import { request } from "../api/client.ts";
import type { AllowedRegistry } from "../api/types/AllowedRegistry.ts";
import type { RegistryAccess } from "../api/types/RegistryAccess.ts";
import type { RegistryContent } from "../api/types/RegistryContent.ts";
import type { RegistryInput } from "../api/types/RegistryInput.ts";
import type { RegistryTest } from "../api/types/RegistryTest.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  PasswordInput,
  Radios,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { REGISTRIES_PAGE, registriesQuery, registryQuery } from "./registries.ts";

const FIELDS = ["name", "address", "username", "key"];

export function NewRegistry() {
  usePageTitle(t.registries.add);
  return (
    <div className="stack edit">
      <BackLink to={REGISTRIES_PAGE}>{t.registries.title}</BackLink>
      <h1>{t.registries.add}</h1>
      <RegistryForm known={null} />
    </div>
  );
}

export function EditRegistry() {
  const id = useParams()["id"]!;
  const content = useQuery({ ...registryQuery(id), refetchOnWindowFocus: false });
  const known = content.data?.registry;
  const title = t.common.editing(known?.name ?? "…");
  usePageTitle(title);
  if (known) {
    return (
      <div className="stack edit">
        <BackLink to={`${REGISTRIES_PAGE}/${id}`}>{known.name}</BackLink>
        <h1>{title}</h1>
        <RegistryForm key={id} known={known} />
      </div>
    );
  }
  return content.error ? (
    <LoadFailure error={content.error} retry={() => void content.refetch()} />
  ) : (
    <Loading />
  );
}

function RegistryForm({ known }: { known: AllowedRegistry | null }) {
  const queryClient = useQueryClient();
  const saved = {
    name: known?.name ?? "",
    address: known?.address ?? "",
    open: known?.username == null,
    username: known?.username ?? "",
    key: "",
  };
  const [typed, setTyped] = useState(saved);
  const { name, address, open, username, key } = typed;
  const access: RegistryAccess | null = open ? null : { username, key: key === "" ? null : key };
  const tested: RegistryTest = { id: known?.id ?? null, address, access };

  const test = useAction({
    mutationFn: (body: RegistryTest) => request<void>("POST", "/auth/registries/test", { body }),
  });
  // The outcome is about what was tested, not about what was typed since.
  const current = JSON.stringify(test.variables) === JSON.stringify(tested);
  const changed = JSON.stringify(typed) !== JSON.stringify(saved);

  const save = useAction({
    mutationFn: (body: RegistryInput) =>
      known
        ? request<RegistryContent>("PUT", `/auth/registries/${known.id}`, { body })
        : request<RegistryContent>("POST", "/auth/registries", { body }),
    onSuccess: (content) => {
      queryClient.setQueryData(registryQuery(content.registry.id).queryKey, content);
      void queryClient.invalidateQueries({ ...registriesQuery, exact: true });
    },
    onDone: ({ registry }) => {
      release();
      leave(known ? `${REGISTRIES_PAGE}/${registry.id}` : REGISTRIES_PAGE);
    },
  });
  const toSave = useRef<HTMLFormElement>(null);
  const { dialog, release, leave } = useUnsavedChanges(changed, toSave);

  const failure = current ? test.error : null;
  const change = (part: Partial<typeof typed>) => {
    setTyped((typed) => ({ ...typed, ...part }));
    if (save.error) save.reset();
  };
  const input = (field: "name" | "address" | "username" | "key") => ({
    value: typed[field],
    onChange: (value: string) => change({ [field]: value }),
    error: problemOf(failure, field) ?? problemOf(save.error, field),
  });
  const inPlace = (error: unknown) => FIELDS.some((field) => problemOf(error, field));
  const code = { autoCapitalize: "none", autoComplete: "off", spellCheck: false };
  return (
    <form
      ref={toSave}
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate({ name, address, access });
      }}
    >
      {dialog}
      <TextInput label={t.common.name} help={t.registries.nameHelp} {...input("name")} />
      <TextInput
        label={t.registries.address}
        help={t.registries.addressHelp}
        {...code}
        {...input("address")}
      />
      <Radios
        label={t.registries.access}
        value={open ? "public" : "key"}
        onChange={(value) => change({ open: value === "public" })}
        options={[
          { value: "public", label: t.registries.public },
          { value: "key", label: t.registries.withKey },
        ]}
      />
      {!open && (
        <>
          <TextInput label={t.registries.username} {...code} {...input("username")} />
          <PasswordInput
            label={t.registries.key}
            autoComplete="new-password"
            help={saved.open ? t.registries.keyHelp : t.registries.keyStays}
            {...input("key")}
          />
        </>
      )}
      <div className="row">
        <Button busy={test.isPending} onClick={() => test.mutate(tested)}>
          {t.registries.test}
        </Button>
      </div>
      {current && test.isSuccess && (
        <output className="banner good">{open ? t.registries.answers : t.registries.accepts}</output>
      )}
      {!inPlace(failure) && <ErrorNote error={failure} />}
      {!inPlace(save.error) && <ErrorNote error={save.error} />}
      <div className="row">
        <Button type="submit" primary busy={save.isPending} idle={!changed}>
          {known ? t.common.save : t.registries.add}
        </Button>
        <LinkButton to={known ? `${REGISTRIES_PAGE}/${known.id}` : REGISTRIES_PAGE}>
          {t.common.cancel}
        </LinkButton>
      </div>
    </form>
  );
}

import { useQuery } from "@tanstack/react-query";

import { gitConnectionsQuery } from "@/shared/git";
import { useTranslation } from "@/shared/i18n";
import { SelectField, TextField } from "@/shared/ui";

import type { SourceForm } from "../sourceForm";
import { RepositoryPicker } from "./RepositoryPicker";

function AddressFields({ form }: { form: SourceForm }) {
  const { t } = useTranslation("applications");
  return (
    <div className="grid gap-4 md:grid-cols-[2fr_1fr]">
      <TextField
        label={t("fields.url")}
        placeholder="git@github.com:acme/web.git"
        hint={t("fields.urlHint")}
        spellCheck={false}
        error={form.formState.errors.url ? t("validation.required", { ns: "auth" }) : undefined}
        {...form.register("url", { required: true })}
      />
      <TextField label={t("fields.branch")} placeholder="main" spellCheck={false} {...form.register("branch")} />
    </div>
  );
}

export function RepositoryFields({ form }: { form: SourceForm }) {
  const { t } = useTranslation("applications");
  const connections = useQuery(gitConnectionsQuery);
  const connectionId = form.watch("connectionId");
  const connection = connections.data?.find((candidate) => candidate.id === connectionId);
  const change = (id: string): void => {
    form.setValue("connectionId", id, { shouldDirty: true });
    form.setValue("url", "", { shouldDirty: true });
    form.setValue("branch", "", { shouldDirty: true });
  };

  return (
    <>
      {connections.data?.length ? (
        <SelectField
          label={t("fields.connection")}
          className="md:max-w-xs"
          value={connectionId}
          options={[
            { value: "", label: t("git.byAddress") },
            ...connections.data.map(({ id, name }) => ({ value: id, label: name })),
          ]}
          onChange={(event) => change(event.target.value)}
        />
      ) : null}
      {connection ? <RepositoryPicker key={connection.id} form={form} connection={connection} /> : <AddressFields form={form} />}
    </>
  );
}

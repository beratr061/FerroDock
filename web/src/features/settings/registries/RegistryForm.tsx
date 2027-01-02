import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { ServerSelect } from "@/shared/servers";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { useSaveRegistry, type Registry } from "./api";

interface FormValues {
  host: string;
  username: string;
  password: string;
  serverId: string;
}

const EMPTY: FormValues = { host: "", username: "", password: "", serverId: "" };

function valuesOf(registry: Registry): FormValues {
  return { ...EMPTY, host: registry.host, username: registry.username, serverId: registry.server_id ?? "" };
}

export function RegistryForm({ registry, onDone }: { registry?: Registry | undefined; onDone: () => void }) {
  const { t } = useTranslation("settings");
  const save = useSaveRegistry(registry?.id);
  const form = useForm<FormValues>({
    defaultValues: registry ? valuesOf(registry) : EMPTY,
  });
  const errors = form.formState.errors;
  const required = t("validation.required", { ns: "auth" });
  const onSubmit = form.handleSubmit(({ host, username, password, serverId }) =>
    save.mutate(
      { host, username, password: password || null, server_id: serverId || null },
      { onSuccess: onDone },
    ),
  );

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 border-b border-border p-4 last:border-b-0">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <div className="grid gap-4 md:grid-cols-2">
        <TextField
          label={t("registries.host")}
          placeholder="ghcr.io"
          hint={t("registries.hostHint")}
          spellCheck={false}
          autoCapitalize="none"
          error={errors.host ? required : undefined}
          {...form.register("host", { required: true })}
        />
        <ServerSelect label={t("registries.server")} {...form.register("serverId")} />
      </div>
      <div className="grid gap-4 md:grid-cols-2">
        <TextField
          label={t("registries.username")}
          spellCheck={false}
          autoCapitalize="none"
          autoComplete="off"
          error={errors.username ? required : undefined}
          {...form.register("username", { required: true })}
        />
        <TextField
          label={t("registries.password")}
          type="password"
          autoComplete="new-password"
          hint={t(registry ? "registries.passwordStored" : "registries.passwordHint")}
          error={errors.password ? required : undefined}
          {...form.register("password", { required: registry === undefined })}
        />
      </div>
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onDone}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={save.isPending}>
          {t("registries.save")}
        </Button>
      </div>
    </form>
  );
}

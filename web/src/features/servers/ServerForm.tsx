import { useForm, type UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import type { Server } from "@/shared/servers";
import { Button, Checkbox, InlineAlert, SelectField, TextField } from "@/shared/ui";

import { useSaveServer, type ServerRequest } from "./api";
import type { SshKey } from "./keys/api";

interface FormValues {
  name: string;
  host: string;
  port: string;
  username: string;
  sshKeyId: string;
  proxy: boolean;
  terminal: boolean;
}

const EMPTY: FormValues = { name: "", host: "", port: "22", username: "root", sshKeyId: "", proxy: true, terminal: false };

function toForm(server: Server | null, defaultKeyId: string): FormValues {
  if (!server) {
    return { ...EMPTY, sshKeyId: defaultKeyId };
  }
  return {
    name: server.name,
    host: server.host,
    port: String(server.port),
    username: server.username,
    sshKeyId: server.ssh_key_id,
    proxy: server.proxy_enabled,
    terminal: server.terminal_enabled,
  };
}

function toRequest(values: FormValues): ServerRequest {
  return {
    name: values.name,
    host: values.host,
    port: Number(values.port),
    username: values.username,
    ssh_key_id: values.sshKeyId,
    proxy_enabled: values.proxy,
    terminal_enabled: values.terminal,
  };
}

function validPort(value: string): boolean {
  const port = Number(value);
  return Number.isInteger(port) && port >= 1 && port <= 65_535;
}

function ConnectionFields({ form, keys }: { form: UseFormReturn<FormValues>; keys: SshKey[] }) {
  const { t } = useTranslation("servers");
  const errors = form.formState.errors;
  const required = t("validation.required", { ns: "auth" });
  return (
    <>
      <div className="grid items-start gap-4 md:grid-cols-[2fr_3fr_1fr]">
        <TextField label={t("form.name")} error={errors.name ? required : undefined} {...form.register("name", { required: true, maxLength: 100 })} />
        <TextField label={t("form.host")} placeholder="203.0.113.9" spellCheck={false} error={errors.host ? required : undefined} {...form.register("host", { required: true })} />
        <TextField label={t("form.port")} inputMode="numeric" error={errors.port ? t("form.portInvalid") : undefined} {...form.register("port", { validate: validPort })} />
      </div>
      <div className="grid items-start gap-4 md:grid-cols-2">
        <TextField
          label={t("form.username")}
          hint={t("form.usernameHint")}
          spellCheck={false}
          error={errors.username ? required : undefined}
          {...form.register("username", { required: true })}
        />
        <SelectField label={t("form.key")} options={keys.map((key) => ({ value: key.id, label: key.name }))} {...form.register("sshKeyId", { required: true })} />
      </div>
    </>
  );
}

interface ServerFormProps {
  server: Server | null;
  keys: SshKey[];
  preferredKeyId?: string | undefined;
  onSaved: (server: Server) => void;
  onCancel?: () => void;
}

export function ServerForm({ server, keys, preferredKeyId, onSaved, onCancel }: ServerFormProps) {
  const { t } = useTranslation("servers");
  const save = useSaveServer(server?.id ?? null);
  const form = useForm<FormValues>({ defaultValues: toForm(server, preferredKeyId ?? keys[0]?.id ?? "") });
  const onSubmit = form.handleSubmit((values) => save.mutate(toRequest(values), { onSuccess: onSaved }));

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <ConnectionFields form={form} keys={keys} />
      <div className="flex flex-col gap-2">
        <Checkbox label={t("form.proxy")} {...form.register("proxy")} />
        <Checkbox label={t("form.terminal")} {...form.register("terminal")} />
      </div>
      <div className="flex justify-end gap-2">
        {onCancel ? (
          <Button variant="ghost" onClick={onCancel}>
            {t("actions.cancel", { ns: "common" })}
          </Button>
        ) : null}
        <Button type="submit" busy={save.isPending}>
          {server ? t("form.save") : t("form.add")}
        </Button>
      </div>
    </form>
  );
}

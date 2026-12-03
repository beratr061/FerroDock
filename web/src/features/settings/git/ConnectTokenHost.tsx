import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { useConnectGitHost, type GitHostKind } from "./api";

const DEFAULT_URLS: Record<GitHostKind, string> = { gitlab: "https://gitlab.com", gitea: "" };

export function ConnectTokenHost({ kind, onDone }: { kind: GitHostKind; onDone: () => void }) {
  const { t } = useTranslation("settings");
  const connect = useConnectGitHost();
  const form = useForm({ defaultValues: { name: "", base_url: DEFAULT_URLS[kind], token: "" } });
  const errors = form.formState.errors;
  const required = t("validation.required", { ns: "auth" });
  const onSubmit = form.handleSubmit((values) => connect.mutate({ ...values, kind }, { onSuccess: onDone }));

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4">
      {connect.isError ? <InlineAlert tone="danger">{errorMessage(connect.error, t)}</InlineAlert> : null}
      <p className="max-w-2xl text-muted">{t(`git.tokenNote.${kind}`)}</p>
      <div className="grid gap-4 md:grid-cols-2">
        <TextField
          label={t("git.name")}
          placeholder="Acme"
          error={errors.name ? required : undefined}
          {...form.register("name", { required: true, maxLength: 100 })}
        />
        <TextField
          label={t("git.baseUrl")}
          placeholder="https://git.example.com"
          spellCheck={false}
          error={errors.base_url ? required : undefined}
          {...form.register("base_url", { required: true })}
        />
      </div>
      <TextField
        label={t("git.token")}
        type="password"
        autoComplete="new-password"
        error={errors.token ? required : undefined}
        {...form.register("token", { required: true })}
      />
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onDone}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={connect.isPending}>
          {t("git.connect")}
        </Button>
      </div>
    </form>
  );
}

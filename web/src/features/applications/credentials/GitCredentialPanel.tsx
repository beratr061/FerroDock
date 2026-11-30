import { LockKeyIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { gitCredentialQuery, useClearGitCredential, useSaveGitCredential } from "./api";

interface FormValues {
  username: string;
  token: string;
}

export function GitCredentialPanel({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const status = useQuery(gitCredentialQuery(applicationId));
  const save = useSaveGitCredential(applicationId);
  const clear = useClearGitCredential(applicationId);
  const form = useForm<FormValues>({ values: { username: status.data?.username ?? "", token: "" } });
  const failure = save.error ?? clear.error;
  const onSubmit = form.handleSubmit((values) => save.mutate(values, { onSuccess: () => form.resetField("token") }));

  return (
    <section className="flex flex-col gap-3">
      <div className="flex flex-col gap-1">
        <h2 className="flex items-center gap-2 text-lg text-text">
          <LockKeyIcon size={18} aria-hidden />
          {t("gitCredential.title")}
        </h2>
        <p className="max-w-2xl text-muted">{t("gitCredential.description")}</p>
      </div>
      <form onSubmit={onSubmit} noValidate className="flex flex-col gap-3 rounded-panel border border-border bg-surface p-4">
        {failure ? <InlineAlert tone="danger">{errorMessage(failure, t)}</InlineAlert> : null}
        <p className="text-[13px] text-subtle">
          {status.data?.configured ? t("gitCredential.stored", { user: status.data.username }) : t("gitCredential.none")}
        </p>
        <div className="grid gap-3 md:grid-cols-2">
          <TextField
            label={t("gitCredential.username")}
            placeholder="x-access-token"
            hint={t("gitCredential.usernameHint")}
            autoComplete="off"
            spellCheck={false}
            {...form.register("username", { required: true })}
          />
          <TextField
            label={t("gitCredential.token")}
            type="password"
            autoComplete="new-password"
            {...form.register("token", { required: true })}
          />
        </div>
        <div className="flex flex-wrap justify-end gap-2">
          {status.data?.configured ? (
            <Button variant="ghost" busy={clear.isPending} onClick={() => clear.mutate()}>
              {t("gitCredential.remove")}
            </Button>
          ) : null}
          <Button type="submit" busy={save.isPending}>
            {t("gitCredential.save")}
          </Button>
        </div>
      </form>
    </section>
  );
}

import { GithubLogoIcon } from "@phosphor-icons/react";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { useStartGithubApp } from "./api";

export function ConnectGithub({ onCancel }: { onCancel: () => void }) {
  const { t } = useTranslation("settings");
  const start = useStartGithubApp();
  const form = useForm({ defaultValues: { organization: "" } });
  const onSubmit = form.handleSubmit(({ organization }) => start.mutate(organization.trim() || null));

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4">
      {start.isError ? <InlineAlert tone="danger">{errorMessage(start.error, t)}</InlineAlert> : null}
      <p className="max-w-2xl text-muted">{t("git.githubNote")}</p>
      <TextField
        label={t("git.organization")}
        hint={t("git.organizationHint")}
        placeholder="acme"
        spellCheck={false}
        className="md:max-w-sm"
        {...form.register("organization")}
      />
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onCancel}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={start.isPending || start.isSuccess} icon={<GithubLogoIcon size={16} aria-hidden />}>
          {t("git.continueGithub")}
        </Button>
      </div>
    </form>
  );
}

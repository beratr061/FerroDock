import { GitBranchIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, StatusBadge } from "@/shared/ui";

import { repositoryHookQuery, useInstallRepositoryHook } from "./api";

export function RepositoryHookPanel({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const hook = useQuery(repositoryHookQuery(applicationId));
  const install = useInstallRepositoryHook(applicationId);
  const failure = install.error ?? hook.error;
  const state = hook.data?.state;

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="flex items-center gap-2 text-lg text-text">
          <GitBranchIcon size={18} aria-hidden />
          {t("webhook.title")}
        </h2>
        <p className="max-w-2xl text-muted">{t("repositoryHook.description")}</p>
      </header>
      <div className="flex flex-col items-start gap-3 rounded-panel border border-border bg-surface p-4">
        {failure ? <InlineAlert tone="danger">{errorMessage(failure, t)}</InlineAlert> : null}
        {hook.isPending ? <div aria-hidden className="skeleton h-6 w-40" /> : null}
        {state ? (
          <StatusBadge tone={state === "missing" ? "warning" : "success"} label={t(`repositoryHook.states.${state}`)} />
        ) : null}
        {state === "missing" ? (
          <Button busy={install.isPending} onClick={() => install.mutate()}>
            {t("repositoryHook.install")}
          </Button>
        ) : null}
      </div>
    </section>
  );
}

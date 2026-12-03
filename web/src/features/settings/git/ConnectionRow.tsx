import { useState } from "react";
import type { Icon } from "@phosphor-icons/react";
import { ArrowSquareOutIcon, GitBranchIcon, GithubLogoIcon, GitlabLogoIcon } from "@phosphor-icons/react";
import { useForm } from "react-hook-form";

import type { GitConnection } from "@/shared/git";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, TextField } from "@/shared/ui";

import { useDeleteGitConnection, useReplaceGitToken } from "./api";

const ICONS: Record<string, Icon> = { github: GithubLogoIcon, gitlab: GitlabLogoIcon };

function TokenForm({ connectionId, onDone }: { connectionId: string; onDone: () => void }) {
  const { t } = useTranslation("settings");
  const replace = useReplaceGitToken(connectionId);
  const form = useForm({ defaultValues: { token: "" } });
  const missing = form.formState.errors.token ? t("validation.required", { ns: "auth" }) : undefined;
  const onSubmit = form.handleSubmit(({ token }) => replace.mutate(token, { onSuccess: onDone }));

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex w-full flex-col gap-3">
      <TextField
        label={t("git.newToken")}
        type="password"
        autoComplete="new-password"
        className="md:max-w-md"
        error={replace.isError ? errorMessage(replace.error, t) : missing}
        {...form.register("token", { required: true })}
      />
      <div className="flex gap-2">
        <Button type="submit" variant="secondary" busy={replace.isPending}>
          {t("git.saveToken")}
        </Button>
        <Button variant="ghost" onClick={onDone}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
      </div>
    </form>
  );
}

function Actions({ connection, onReplace }: { connection: GitConnection; onReplace: () => void }) {
  const { t } = useTranslation("settings");
  const remove = useDeleteGitConnection(connection.id);
  const [confirming, setConfirming] = useState(false);

  return (
    <div className="flex flex-col items-end gap-2">
      <div className="flex flex-wrap items-center gap-2">
        {connection.app_url ? (
          <a
            href={`${connection.app_url}/installations/new`}
            target="_blank"
            rel="noreferrer"
            className="press inline-flex h-9 items-center gap-2 rounded-control border border-border px-3.5 font-medium text-text hover:bg-surface-raised"
          >
            <ArrowSquareOutIcon size={16} aria-hidden />
            {t("git.chooseRepositories")}
          </a>
        ) : (
          <Button variant="secondary" onClick={onReplace}>
            {t("git.replaceToken")}
          </Button>
        )}
        {confirming ? (
          <>
            <Button variant="ghost" onClick={() => setConfirming(false)}>
              {t("actions.cancel", { ns: "common" })}
            </Button>
            <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate()}>
              {t("git.confirmRemove")}
            </Button>
          </>
        ) : (
          <Button variant="ghost" onClick={() => setConfirming(true)}>
            {t("git.remove")}
          </Button>
        )}
      </div>
      {remove.isError ? <p className="text-[13px] text-danger">{errorMessage(remove.error, t)}</p> : null}
    </div>
  );
}

export function ConnectionRow({ connection }: { connection: GitConnection }) {
  const { t, i18n } = useTranslation("settings");
  const [replacing, setReplacing] = useState(false);
  const when = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  const HostIcon = ICONS[connection.kind] ?? GitBranchIcon;

  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex min-w-0 items-center gap-3">
        <HostIcon size={18} aria-hidden className="shrink-0 text-muted" />
        <div className="min-w-0">
          <p className="truncate font-medium text-text">{connection.name}</p>
          <p className="truncate font-mono text-[12px] text-subtle">{connection.base_url}</p>
          <p className="text-[13px] text-subtle">
            {connection.last_delivery_at
              ? t("git.lastDelivery", { when: when.format(new Date(connection.last_delivery_at)) })
              : t("git.noDelivery")}
          </p>
        </div>
      </div>
      <Actions connection={connection} onReplace={() => setReplacing(true)} />
      {replacing ? <TokenForm connectionId={connection.id} onDone={() => setReplacing(false)} /> : null}
    </li>
  );
}

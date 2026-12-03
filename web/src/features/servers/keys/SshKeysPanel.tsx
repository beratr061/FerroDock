import { useState } from "react";
import { KeyIcon, PlusIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, CopyButton } from "@/shared/ui";

import { useDeleteSshKey, type SshKey } from "./api";
import { SshKeyForm } from "./SshKeyForm";

function KeyRow({ sshKey }: { sshKey: SshKey }) {
  const { t, i18n } = useTranslation("servers");
  const remove = useDeleteSshKey();
  const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" });
  const used = sshKey.last_used_at
    ? t("keys.lastUsed", { date: date.format(new Date(sshKey.last_used_at)) })
    : t("keys.neverUsed");
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex min-w-0 items-center gap-3">
        <KeyIcon size={18} aria-hidden className="shrink-0 text-muted" />
        <div className="min-w-0">
          <p className="truncate font-medium text-text">{sshKey.name}</p>
          <p className="truncate font-mono text-[12px] text-subtle">{sshKey.fingerprint}</p>
          <p className="text-[12px] text-subtle">{used}</p>
          {remove.isError ? <p className="text-[13px] text-danger">{errorMessage(remove.error, t)}</p> : null}
        </div>
      </div>
      <div className="flex gap-2">
        <CopyButton value={sshKey.public_key} label={t("keys.copyPublic")} />
        <Button variant="ghost" busy={remove.isPending} onClick={() => remove.mutate(sshKey.id)}>
          {t("keys.remove")}
        </Button>
      </div>
    </li>
  );
}

export function SshKeysPanel({ keys }: { keys: SshKey[] }) {
  const { t } = useTranslation("servers");
  const [adding, setAdding] = useState(false);

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex max-w-2xl flex-col gap-1">
          <h2 className="text-lg text-text">{t("keys.title")}</h2>
          <p className="text-muted">{t("keys.description")}</p>
        </div>
        {adding ? null : (
          <Button variant="secondary" icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setAdding(true)}>
            {t("keys.add")}
          </Button>
        )}
      </header>
      <div className="rounded-panel border border-border bg-surface">
        {adding ? <SshKeyForm onDone={() => setAdding(false)} /> : null}
        {keys.length === 0 && !adding ? <p className="px-4 py-6 text-muted">{t("keys.empty")}</p> : null}
        <ul>
          {keys.map((key) => (
            <KeyRow key={key.id} sshKey={key} />
          ))}
        </ul>
      </div>
    </section>
  );
}

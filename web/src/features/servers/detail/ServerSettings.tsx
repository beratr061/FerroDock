import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";

import { ApiError } from "@/shared/api/client";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import type { Server } from "@/shared/servers";
import { Button, Checkbox, InlineAlert } from "@/shared/ui";

import { useDeleteServer, useSetPanelTerminal } from "../api";
import type { SshKey } from "../keys/api";
import { ServerForm } from "../ServerForm";

export function PanelSettings({ terminalAllowed }: { terminalAllowed: boolean }) {
  const { t } = useTranslation("servers");
  const save = useSetPanelTerminal();
  return (
    <section className="flex flex-col gap-3 rounded-panel border border-border bg-surface p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <Checkbox
        label={t("panel.allowTerminal")}
        checked={terminalAllowed}
        disabled={save.isPending}
        onChange={(event) => save.mutate(event.target.checked)}
      />
      <p className="max-w-2xl text-muted">{t("panel.terminalWarning")}</p>
    </section>
  );
}

function DeleteServer({ server }: { server: Server }) {
  const { t } = useTranslation("servers");
  const navigate = useNavigate();
  const remove = useDeleteServer(server.id);
  const [confirming, setConfirming] = useState(false);
  const inUse = remove.error instanceof ApiError && remove.error.code === "SERVER_IN_USE";
  const submit = (abandon: boolean): void =>
    remove.mutate(abandon, { onSuccess: () => void navigate({ to: "/servers" }) });

  return (
    <section className="flex flex-col items-start gap-3 rounded-panel border border-border bg-surface p-4">
      <h2 className="text-lg text-text">{t("remove.title")}</h2>
      <p className="max-w-2xl text-muted">{t("remove.description")}</p>
      {remove.isError ? <InlineAlert tone="danger">{errorMessage(remove.error, t)}</InlineAlert> : null}
      {confirming ? (
        <Button variant="danger" busy={remove.isPending} onClick={() => submit(inUse)}>
          {t(inUse ? "remove.abandon" : "remove.confirm")}
        </Button>
      ) : (
        <Button variant="danger" onClick={() => setConfirming(true)}>
          {t("remove.start")}
        </Button>
      )}
    </section>
  );
}

export function ServerSettings({ server, keys }: { server: Server; keys: SshKey[] }) {
  const { t } = useTranslation("servers");
  const [saved, setSaved] = useState(false);
  return (
    <>
      <section className="rounded-panel border border-border bg-surface">
        {saved ? (
          <div className="px-4 pt-4">
            <InlineAlert tone="success">{t("form.saved")}</InlineAlert>
          </div>
        ) : null}
        <ServerForm server={server} keys={keys} onSaved={() => setSaved(true)} />
      </section>
      <DeleteServer server={server} />
    </>
  );
}

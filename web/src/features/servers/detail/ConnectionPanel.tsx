import { useState } from "react";
import { ArrowClockwiseIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import type { Server } from "@/shared/servers";
import { Button, CopyButton, InlineAlert } from "@/shared/ui";

import { useCheckServer, useTrustHostKey } from "../api";
import { authorizeCommand, type SshKey } from "../keys/api";
import { ServerFacts } from "./ServerFacts";
import { SetupForm } from "./SetupForm";

function AuthorizeKey({ sshKey }: { sshKey: SshKey }) {
  const { t } = useTranslation("servers");
  const command = authorizeCommand(sshKey);
  return (
    <div className="flex flex-col gap-2">
      <p className="text-muted">{t("connection.authorize")}</p>
      <div className="flex items-start gap-2">
        <code className="min-w-0 flex-1 rounded-control border border-border bg-bg p-3 font-mono text-[12px] break-all text-text">
          {command}
        </code>
        <CopyButton value={command} />
      </div>
    </div>
  );
}

function ChangedHostKey({ serverId }: { serverId: string }) {
  const { t } = useTranslation("servers");
  const trust = useTrustHostKey(serverId);
  const [confirming, setConfirming] = useState(false);
  return (
    <div className="flex flex-col items-start gap-2">
      <p className="max-w-2xl text-muted">{t("connection.hostKeyChanged")}</p>
      {trust.isError ? <p className="text-[13px] text-danger">{errorMessage(trust.error, t)}</p> : null}
      {confirming ? (
        <Button variant="danger" busy={trust.isPending} onClick={() => trust.mutate()}>
          {t("connection.confirmTrust")}
        </Button>
      ) : (
        <Button variant="secondary" onClick={() => setConfirming(true)}>
          {t("connection.trust")}
        </Button>
      )}
    </div>
  );
}

function Missing({ needs }: { needs: string[] }) {
  const { t } = useTranslation("servers");
  return (
    <div className="flex flex-col gap-1">
      <p className="text-text">{t("connection.missing")}</p>
      <ul className="list-disc pl-5 text-muted">
        {needs.map((need) => (
          <li key={need}>{t(`needs.${need}`)}</li>
        ))}
      </ul>
    </div>
  );
}

function SetupOutput({ output }: { output: string }) {
  const { t } = useTranslation("servers");
  return (
    <details className="text-muted">
      <summary className="cursor-pointer">{t("setup.output")}</summary>
      <pre className="mt-2 max-h-80 overflow-auto rounded-control border border-border bg-bg p-3 font-mono text-[12px] whitespace-pre-wrap text-text">
        {output}
      </pre>
    </details>
  );
}

function NextStep({ server, sshKey }: { server: Server; sshKey: SshKey | undefined }) {
  const { t } = useTranslation("servers");
  if (server.status === "preparing") {
    return <InlineAlert tone="info">{t("setup.running")}</InlineAlert>;
  }
  if (server.error_code === "SERVER_HOST_KEY_CHANGED") {
    return <ChangedHostKey serverId={server.id} />;
  }
  if (!server.host_key_fingerprint || server.error_code === "SERVER_LOGIN_REFUSED") {
    return sshKey ? <AuthorizeKey sshKey={sshKey} /> : null;
  }
  return server.status === "ready" ? null : <SetupForm server={server} />;
}

export function ConnectionPanel({ server, keys }: { server: Server; keys: SshKey[] }) {
  const { t } = useTranslation("servers");
  const check = useCheckServer(server.id);
  const missing = server.report?.missing ?? [];
  const reason = server.error_code ? t(`errors.${server.error_code}`, { ns: "common", defaultValue: server.error_code }) : null;

  return (
    <section className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-lg text-text">{t("connection.title")}</h2>
        <Button
          variant="secondary"
          icon={<ArrowClockwiseIcon size={16} aria-hidden />}
          busy={check.isPending}
          disabled={server.status === "preparing"}
          onClick={() => check.mutate()}
        >
          {t(server.host_key_fingerprint ? "connection.recheck" : "connection.check")}
        </Button>
      </div>
      {check.isError ? <InlineAlert tone="danger">{errorMessage(check.error, t)}</InlineAlert> : null}
      {reason ? <InlineAlert tone="danger">{reason}</InlineAlert> : null}
      <ServerFacts server={server} />
      {missing.length > 0 && server.status !== "preparing" ? <Missing needs={missing} /> : null}
      <NextStep server={server} sshKey={keys.find((key) => key.id === server.ssh_key_id)} />
      {server.report?.setup_output && server.status !== "preparing" ? <SetupOutput output={server.report.setup_output} /> : null}
    </section>
  );
}

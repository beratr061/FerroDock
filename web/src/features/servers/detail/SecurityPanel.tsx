import { useQuery } from "@tanstack/react-query";

import type { Schemas } from "@/shared/api/client";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, StatusBadge, type StatusTone } from "@/shared/ui";

import { auditQuery } from "../api";

type Audit = Schemas["ServerAuditDto"];
type Safety = Schemas["SafetyDto"];
type OpenPort = Schemas["OpenPortDto"];

const CHECKS = ["firewall", "root_login", "password_login", "intrusion_guard", "automatic_updates", "updates"] as const;

const SAFETY_TONES: Record<Safety, StatusTone> = { good: "success", warning: "warning", risk: "danger", unknown: "neutral" };

const EXPOSURE_TONES: Record<OpenPort["exposure"], StatusTone> = {
  internal: "neutral",
  expected: "success",
  unusual: "warning",
  dangerous: "danger",
};

function Checks({ audit }: { audit: Audit }) {
  const { t } = useTranslation("servers");
  const counts = { pending: audit.pending_updates ?? 0, security: audit.security_updates ?? 0 };
  return (
    <ul className="rounded-panel border border-border bg-surface">
      {CHECKS.map((check) => (
        <li key={check} className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
          <div className="min-w-0 flex-1 basis-64">
            <p className="font-medium text-text">{t(`security.checks.${check}.title`)}</p>
            <p className="text-[13px] text-muted">{audit[check] === "unknown" ? t("security.unknown") : t(`security.checks.${check}.${audit[check]}`, counts)}</p>
          </div>
          <StatusBadge tone={SAFETY_TONES[audit[check]]} label={t(`security.safety.${audit[check]}`)} />
        </li>
      ))}
    </ul>
  );
}

function Ports({ ports }: { ports: OpenPort[] }) {
  const { t } = useTranslation("servers");
  return (
    <div className="flex flex-col gap-2">
      <h3 className="font-medium text-text">{t("security.ports")}</h3>
      <p className="text-muted">{t("security.portsHint")}</p>
      <ul className="rounded-panel border border-border bg-surface">
        {ports.map((port) => (
          <li
            key={`${port.protocol}-${port.port}-${port.exposure}`}
            className="flex items-center justify-between gap-3 border-b border-border px-4 py-2.5 last:border-b-0"
          >
            <span className="min-w-0 truncate font-mono text-[13px] text-text">
              {`${port.port}/${port.protocol}`}
              {port.process ? <span className="ml-3 text-subtle">{port.process}</span> : null}
            </span>
            <StatusBadge tone={EXPOSURE_TONES[port.exposure]} label={t(`security.exposure.${port.exposure}`)} />
          </li>
        ))}
      </ul>
    </div>
  );
}

export function SecurityPanel({ server }: { server: string }) {
  const { t } = useTranslation("servers");
  const audit = useQuery(auditQuery(server));

  return (
    <section className="flex flex-col gap-4">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <p className="max-w-2xl text-muted">{t("security.description")}</p>
        <Button variant="secondary" busy={audit.isFetching} onClick={() => void audit.refetch()}>
          {t("security.again")}
        </Button>
      </header>
      {audit.isPending ? <div aria-hidden className="skeleton h-64" /> : null}
      {audit.isError ? <InlineAlert tone="danger">{errorMessage(audit.error, t)}</InlineAlert> : null}
      {audit.data ? (
        <>
          {audit.data.complete ? null : <InlineAlert tone="info">{t("security.incomplete")}</InlineAlert>}
          {audit.data.reboot_required ? <InlineAlert tone="warning">{t("security.reboot")}</InlineAlert> : null}
          <Checks audit={audit.data} />
          {audit.data.ports.length > 0 ? <Ports ports={audit.data.ports} /> : null}
        </>
      ) : null}
    </section>
  );
}

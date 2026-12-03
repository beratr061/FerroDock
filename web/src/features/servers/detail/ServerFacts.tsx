import type { ReactNode } from "react";

import { useTranslation } from "@/shared/i18n";
import type { Server } from "@/shared/servers";

import { gigabytes } from "../presentation";

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="text-[12px] text-subtle">{label}</dt>
      <dd className="break-words text-text">{children}</dd>
    </div>
  );
}

export function ServerFacts({ server }: { server: Server }) {
  const { t } = useTranslation("servers");
  const report = server.report;
  if (!report) {
    return null;
  }
  return (
    <dl className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
      <Fact label={t("facts.system")}>{`${report.os} · ${report.arch}`}</Fact>
      <Fact label={t("facts.resources")}>{t("facts.cores", { cpus: report.cpus, memory: gigabytes(report.memory_mb) })}</Fact>
      <Fact label={t("facts.disk")}>
        {t("facts.free", { free: gigabytes(report.disk_free_mb), total: gigabytes(report.disk_total_mb) })}
      </Fact>
      <Fact label={t("facts.docker")}>{report.docker_version ?? t("facts.none")}</Fact>
      <Fact label={t("facts.address")}>{server.address ?? t("facts.none")}</Fact>
      <div className="min-w-0 sm:col-span-2 lg:col-span-3">
        <Fact label={t("facts.hostKey")}>
          <span className="font-mono text-[12px] break-all">{server.host_key_fingerprint}</span>
        </Fact>
      </div>
    </dl>
  );
}

import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { formatBytes } from "@/shared/lib/formatBytes";
import { InlineAlert } from "@/shared/ui";

import { cleanupQuery, isRunning, type CleanupOverview } from "./api";
import { CleanupActions } from "./CleanupActions";
import { CleanupForm } from "./CleanupForm";
import { CleanupHistory } from "./CleanupHistory";

function DiskUsage({ disk }: { disk: NonNullable<CleanupOverview["disk"]> }) {
  const { t, i18n } = useTranslation("settings");
  const size = (bytes: number) => formatBytes(bytes, i18n.language);
  return (
    <p className="flex flex-wrap justify-between gap-2 rounded-panel border border-border bg-surface p-4">
      <span className="font-medium text-text">{t("cleanup.disk", { percent: disk.used_percent })}</span>
      <span className="text-muted tabular-nums">
        {t("cleanup.diskFree", { free: size(disk.available_bytes), total: size(disk.total_bytes) })}
      </span>
    </p>
  );
}

function Overview({ overview }: { overview: CleanupOverview }) {
  const { t, i18n } = useTranslation("settings");
  const time = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  return (
    <>
      {overview.disk ? <DiskUsage disk={overview.disk} /> : null}
      <CleanupActions busy={overview.runs.some(isRunning)} />
      <CleanupForm overview={overview} />
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h3 className="font-medium text-text">{t("cleanup.history")}</h3>
          {overview.enabled && overview.next_run_at ? (
            <p className="text-[13px] text-subtle">{t("cleanup.next", { time: time.format(new Date(overview.next_run_at)) })}</p>
          ) : null}
        </div>
        <CleanupHistory runs={overview.runs} />
      </div>
    </>
  );
}

export function CleanupPage() {
  const { t } = useTranslation("settings");
  const overview = useQuery(cleanupQuery);
  return (
    <section className="flex flex-col gap-5">
      <header className="flex max-w-xl flex-col gap-1">
        <h2 className="text-lg text-text">{t("cleanup.title")}</h2>
        <p className="text-muted">{t("cleanup.description")}</p>
      </header>
      {overview.isError ? <InlineAlert tone="danger">{errorMessage(overview.error, t)}</InlineAlert> : null}
      {overview.isPending ? <div aria-hidden className="skeleton h-24" /> : null}
      {overview.data ? <Overview overview={overview.data} /> : null}
    </section>
  );
}

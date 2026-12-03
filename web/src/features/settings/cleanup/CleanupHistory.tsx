import { useTranslation } from "@/shared/i18n";
import { formatBytes } from "@/shared/lib/formatBytes";
import { StatusBadge, type StatusTone } from "@/shared/ui";

import type { CleanupRun } from "./api";

const TONES: Record<CleanupRun["status"], StatusTone> = {
  queued: "info",
  running: "warning",
  succeeded: "success",
  failed: "danger",
  cancelled: "neutral",
};

function RunRow({ run }: { run: CleanupRun }) {
  const { t, i18n } = useTranslation("settings");
  const time = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  const freed = run.reclaimed_bytes;
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-1 border-b border-border px-4 py-3 last:border-b-0">
      <span className="w-24 shrink-0">
        <StatusBadge tone={TONES[run.status]} label={t(`cleanup.status.${run.status}`)} />
      </span>
      <div className="min-w-0 flex-1 basis-56">
        <p className="text-text">{run.scopes.map((scope) => t(`cleanup.buttons.${scope}`)).join(", ")}</p>
        <p className="text-[12px] text-subtle">
          {time.format(new Date(run.created_at))} · {t(`cleanup.trigger.${run.trigger}`)}
        </p>
        {run.error_code ? (
          <p className="text-[13px] text-danger">{t(`errors.${run.error_code}`, { defaultValue: run.error_code })}</p>
        ) : null}
      </div>
      {typeof freed === "number" ? (
        <span className="text-muted tabular-nums">{t("cleanup.freed", { size: formatBytes(freed, i18n.language) })}</span>
      ) : null}
    </li>
  );
}

export function CleanupHistory({ runs }: { runs: CleanupRun[] }) {
  const { t } = useTranslation("settings");
  if (runs.length === 0) {
    return <p className="text-muted">{t("cleanup.noRuns")}</p>;
  }
  return (
    <ul className="rounded-panel border border-border bg-surface">
      {runs.map((run) => (
        <RunRow key={run.id} run={run} />
      ))}
    </ul>
  );
}

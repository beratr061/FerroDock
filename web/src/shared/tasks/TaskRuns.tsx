import { useState } from "react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { waitForSignal } from "@/shared/realtime";
import { InlineAlert, StatusBadge } from "@/shared/ui";

import { OutputViewport } from "@/shared/output/OutputViewport";
import { RUN_TONES } from "@/shared/output/status";
import { useOutput, type OutputSource } from "@/shared/output/useOutput";
import { fetchTaskLog, taskRunsQuery, type ScheduledTask, type TaskRun } from "./api";

const FOLLOW_INTERVAL_MS = 1_200;

function taskOutput(id: string): OutputSource {
  return {
    read: (offset) => fetchTaskLog(id, offset),
    waitForMore: (signal) => waitForSignal(() => false, FOLLOW_INTERVAL_MS, signal),
  };
}

function RunOutput({ runId }: { runId: string }) {
  return <OutputViewport output={useOutput(runId, taskOutput)} />;
}

function RunRow({ run, selected, onSelect }: { run: TaskRun; selected: boolean; onSelect: () => void }) {
  const { t, i18n } = useTranslation("applications");
  const started = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "medium" });
  const reason = run.error_code
    ? t(`errors.${run.error_code}`, { exit_code: run.exit_code ?? "", defaultValue: run.error_code })
    : null;
  return (
    <li aria-current={selected ? "true" : undefined} className="border-b border-border last:border-b-0 aria-[current=true]:bg-surface-raised">
      <button type="button" onClick={onSelect} className="flex w-full items-center gap-3 px-4 py-2.5 text-left">
        <span className="w-24 shrink-0">
          <StatusBadge tone={RUN_TONES[run.status]} label={t(`deployments.status.${run.status}`)} />
        </span>
        <span className="min-w-0 text-[13px]">
          <span className="block text-text">
            {started.format(new Date(run.created_at))}
            <span className="ml-2 text-subtle">{t(run.manual ? "tasks.manual" : "tasks.scheduled")}</span>
          </span>
          {reason ? <span className="block text-subtle">{reason}</span> : null}
        </span>
      </button>
    </li>
  );
}

export function TaskRuns({ task }: { task: ScheduledTask }) {
  const { t } = useTranslation("applications");
  const runs = useQuery(taskRunsQuery(task));
  const [chosen, setChosen] = useState<string | null>(null);
  const selected = chosen ?? runs.data?.[0]?.id ?? null;

  if (runs.isError) {
    return <InlineAlert tone="danger">{errorMessage(runs.error, t)}</InlineAlert>;
  }
  if (runs.data?.length === 0) {
    return <p className="text-muted">{t("tasks.noRuns")}</p>;
  }
  return (
    <div className="enter-settle grid w-full grid-cols-1 gap-3 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
      <ul className="max-h-80 overflow-auto rounded-control border border-border bg-bg">
        {runs.data?.map((run) => (
          <RunRow key={run.id} run={run} selected={run.id === selected} onSelect={() => setChosen(run.id)} />
        ))}
      </ul>
      {selected ? <RunOutput key={selected} runId={selected} /> : null}
    </div>
  );
}

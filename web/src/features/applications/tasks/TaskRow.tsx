import { useState } from "react";
import { PlayIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, StatusBadge } from "@/shared/ui";

import { isActive, RUN_TONES } from "../output/status";
import { useCancelTaskRun, useDeleteTask, useRunTask, type ScheduledTask } from "./api";
import { TaskRuns } from "./TaskRuns";

function Summary({ task }: { task: ScheduledTask }) {
  const { t, i18n } = useTranslation("applications");
  const time = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  const next = task.enabled ? t("tasks.next", { time: time.format(new Date(task.next_run_at)) }) : t("tasks.paused");
  return (
    <div className="min-w-0 flex-1 basis-64">
      <div className="flex flex-wrap items-center gap-2">
        <p className="font-medium text-text">{task.name}</p>
        {task.last_run ? (
          <StatusBadge tone={RUN_TONES[task.last_run.status]} label={t(`deployments.status.${task.last_run.status}`)} />
        ) : null}
      </div>
      <p className="truncate font-mono text-[12px] text-muted">
        {task.service ? `${task.service}: ` : ""}
        {task.command}
      </p>
      <p className="text-[12px] text-subtle">
        <span className="font-mono">{task.schedule}</span> · {task.timezone} · {next}
      </p>
    </div>
  );
}

function RunButton({ task }: { task: ScheduledTask }) {
  const { t } = useTranslation("applications");
  const run = useRunTask(task.application_id);
  const cancel = useCancelTaskRun(task.application_id);
  const active = task.last_run && isActive(task.last_run.status) ? task.last_run : null;
  const failure = run.error ?? cancel.error;
  return (
    <>
      {failure ? <p className="w-full text-[13px] text-danger">{errorMessage(failure, t)}</p> : null}
      {active ? (
        <Button variant="secondary" busy={cancel.isPending} onClick={() => cancel.mutate(active.id)}>
          {t("tasks.stop")}
        </Button>
      ) : (
        <Button
          variant="secondary"
          icon={<PlayIcon size={16} aria-hidden />}
          busy={run.isPending}
          onClick={() => run.mutate(task.id)}
        >
          {t("tasks.run")}
        </Button>
      )}
    </>
  );
}

function RemoveButton({ task }: { task: ScheduledTask }) {
  const { t } = useTranslation("applications");
  const remove = useDeleteTask(task.application_id);
  const [confirming, setConfirming] = useState(false);
  return confirming ? (
    <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate(task.id)}>
      {t("tasks.confirmRemove")}
    </Button>
  ) : (
    <Button variant="ghost" onClick={() => setConfirming(true)}>
      {t("tasks.remove")}
    </Button>
  );
}

export function TaskRow({ task, onEdit }: { task: ScheduledTask; onEdit: () => void }) {
  const { t } = useTranslation("applications");
  const [open, setOpen] = useState(false);

  return (
    <li className="flex flex-col gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Summary task={task} />
        <div className="flex flex-wrap gap-2">
          <RunButton task={task} />
          <Button variant="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
            {t("tasks.history")}
          </Button>
          <Button variant="ghost" onClick={onEdit}>
            {t("tasks.edit")}
          </Button>
          <RemoveButton task={task} />
        </div>
      </div>
      {open ? <TaskRuns task={task} /> : null}
    </li>
  );
}

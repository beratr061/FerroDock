import { useState } from "react";
import { ClockIcon, PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import type { Application } from "../api";
import { tasksQuery, type ScheduledTask } from "./api";
import { TaskForm } from "./TaskForm";
import { TaskRow } from "./TaskRow";

type Draft = { task: ScheduledTask | null };

export function TasksPanel({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const tasks = useQuery(tasksQuery(application.id));
  const [draft, setDraft] = useState<Draft | null>(null);

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h2 className="flex items-center gap-2 text-lg text-text">
            <ClockIcon size={18} aria-hidden />
            {t("tasks.title")}
          </h2>
          <p className="max-w-2xl text-muted">{t("tasks.description")}</p>
        </div>
        {draft ? null : (
          <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setDraft({ task: null })}>
            {t("tasks.add")}
          </Button>
        )}
      </header>
      {tasks.isError ? <InlineAlert tone="danger">{errorMessage(tasks.error, t)}</InlineAlert> : null}
      <div className="rounded-panel border border-border bg-surface">
        {draft ? (
          <TaskForm
            key={draft.task?.id ?? "new"}
            application={application}
            task={draft.task}
            onDone={() => setDraft(null)}
          />
        ) : null}
        {tasks.isPending ? <div aria-hidden className="skeleton m-4 h-10" /> : null}
        {tasks.data?.length === 0 && !draft ? <p className="px-4 py-6 text-muted">{t("tasks.empty")}</p> : null}
        <ul>
          {tasks.data
            ?.filter((task) => task.id !== draft?.task?.id)
            .map((task) => <TaskRow key={task.id} task={task} onEdit={() => setDraft({ task })} />)}
        </ul>
      </div>
    </section>
  );
}

import { useForm, type UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { ScheduleFields } from "@/shared/schedule";
import { Button, Checkbox, InlineAlert, TextAreaField, TextField } from "@/shared/ui";

import type { Application } from "../api";
import { isCompose } from "../sourceForm";
import { useSaveTask, type ScheduledTask } from "./api";
import { MAX_TIMEOUT_MINUTES, toForm, toRequest, validTimeout, type TaskForm as Values } from "./formValues";

function IdentityFields({ form, compose }: { form: UseFormReturn<Values>; compose: boolean }) {
  const { t } = useTranslation("applications");
  const { name, service, timeoutMinutes } = form.formState.errors;
  const required = t("validation.required", { ns: "auth" });
  return (
    <div className="grid items-start gap-4 md:grid-cols-3">
      <TextField
        label={t("tasks.name")}
        error={name ? required : undefined}
        {...form.register("name", { required: true, maxLength: 100 })}
      />
      {compose ? (
        <TextField
          label={t("tasks.service")}
          placeholder="web"
          spellCheck={false}
          error={service ? required : undefined}
          {...form.register("service", { required: true })}
        />
      ) : null}
      <TextField
        label={t("tasks.timeout")}
        inputMode="decimal"
        error={timeoutMinutes ? t("tasks.timeoutInvalid", { max: MAX_TIMEOUT_MINUTES }) : undefined}
        {...form.register("timeoutMinutes", { validate: validTimeout })}
      />
    </div>
  );
}

interface TaskFormProps {
  application: Application;
  task: ScheduledTask | null;
  onDone: () => void;
}

export function TaskForm({ application, task, onDone }: TaskFormProps) {
  const { t } = useTranslation("applications");
  const save = useSaveTask(application.id, task?.id ?? null);
  const form = useForm<Values>({ defaultValues: toForm(task) });
  const onSubmit = form.handleSubmit((values) => save.mutate(toRequest(values), { onSuccess: onDone }));

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 border-b border-border p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <IdentityFields form={form} compose={isCompose(application)} />
      <TextAreaField
        label={t("tasks.command")}
        hint={t("tasks.commandHint")}
        rows={2}
        {...form.register("command", { required: true })}
      />
      <ScheduleFields control={form.control} register={form.register} />
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Checkbox label={t("tasks.enabled")} {...form.register("enabled")} />
        <div className="flex gap-2">
          <Button variant="ghost" onClick={onDone}>
            {t("actions.cancel", { ns: "common" })}
          </Button>
          <Button type="submit" busy={save.isPending}>
            {t("tasks.save")}
          </Button>
        </div>
      </div>
    </form>
  );
}

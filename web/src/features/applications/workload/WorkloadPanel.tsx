import { GaugeIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { useSaveWorkload, workloadQuery, type WorkloadSettings } from "./api";
import { HealthFields } from "./HealthFields";
import { OptionFields } from "./OptionFields";
import { inRange, limitsRange, toForm, toRequest, type WorkloadForm } from "./workloadForm";

function WorkloadEditor({ applicationId, settings }: { applicationId: string; settings: WorkloadSettings }) {
  const { t } = useTranslation("applications");
  const save = useSaveWorkload(applicationId);
  const form = useForm<WorkloadForm>({ defaultValues: toForm(settings) });
  const errors = form.formState.errors;
  const onSubmit = form.handleSubmit((values) =>
    save.mutate(toRequest(values), { onSuccess: (saved) => form.reset(toForm(saved)) }),
  );
  const range = (key: keyof typeof limitsRange) => ({ min: limitsRange[key][0], max: limitsRange[key][1] });

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <div className="flex flex-wrap items-start gap-3">
        <TextField
          label={t("workload.memory")}
          inputMode="numeric"
          placeholder={t("workload.unlimited")}
          className="w-44"
          error={errors.memory ? t("workload.rangeInvalid", range("memory")) : undefined}
          {...form.register("memory", { validate: (value) => inRange(value, limitsRange.memory, true) })}
        />
        <TextField
          label={t("workload.cpus")}
          inputMode="decimal"
          placeholder={t("workload.unlimited")}
          className="w-44"
          error={errors.cpus ? t("workload.rangeInvalid", range("cpus")) : undefined}
          {...form.register("cpus", { validate: (value) => inRange(value, limitsRange.cpus, true) })}
        />
        <TextField
          label={t("workload.stopGrace")}
          inputMode="numeric"
          className="w-44"
          error={errors.stopGrace ? t("workload.rangeInvalid", range("stopGrace")) : undefined}
          {...form.register("stopGrace", { validate: (value) => inRange(value, limitsRange.stopGrace) })}
        />
      </div>
      <div className="border-t border-border pt-4">
        <HealthFields form={form} />
      </div>
      <div className="border-t border-border pt-4">
        <OptionFields form={form} />
      </div>
      <div className="flex justify-end">
        <Button type="submit" busy={save.isPending} disabled={!form.formState.isDirty}>
          {t("workload.save")}
        </Button>
      </div>
    </form>
  );
}

export function WorkloadPanel({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const workload = useQuery(workloadQuery(applicationId));

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="flex items-center gap-2 text-lg text-text">
          <GaugeIcon size={18} aria-hidden />
          {t("workload.title")}
        </h2>
        <p className="max-w-2xl text-muted">{t("workload.description")}</p>
      </header>
      {workload.isError ? <InlineAlert tone="danger">{errorMessage(workload.error, t)}</InlineAlert> : null}
      {workload.data ? <WorkloadEditor applicationId={applicationId} settings={workload.data} /> : null}
    </section>
  );
}

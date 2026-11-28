import type { UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { SegmentedControl, TextField } from "@/shared/ui";

import { healthRange, inRange, type HealthMode, type WorkloadForm } from "./workloadForm";

type NumberField = "interval" | "timeout" | "retries" | "startPeriod";
const NUMBER_FIELDS: NumberField[] = ["interval", "timeout", "retries", "startPeriod"];

export function HealthFields({ form }: { form: UseFormReturn<WorkloadForm> }) {
  const { t } = useTranslation("applications");
  const mode = form.watch("mode");
  const errors = form.formState.errors;
  const segments: { value: HealthMode; label: string }[] = [
    { value: "none", label: t("workload.health.none") },
    { value: "http", label: t("workload.health.http") },
    { value: "command", label: t("workload.health.command") },
  ];

  return (
    <div className="flex flex-col gap-3">
      <SegmentedControl
        label={t("workload.health.title")}
        value={mode}
        segments={segments}
        onChange={(value) => {
          form.setValue("mode", value, { shouldDirty: true });
          form.setValue("target", value === "http" ? "/" : "", { shouldDirty: true });
        }}
      />
      <p className="max-w-2xl text-[13px] text-subtle">{t(`workload.health.${mode}Hint`)}</p>
      {mode === "none" ? null : (
        <>
          <div className="flex flex-wrap items-start gap-3">
            <TextField
              label={t(mode === "http" ? "workload.health.path" : "workload.health.commandLabel")}
              className="min-w-0 flex-1 basis-64"
              error={errors.target ? t("workload.health.targetInvalid") : undefined}
              {...form.register("target", { validate: (value) => value.trim() !== "" })}
            />
            {mode === "http" ? (
              <TextField
                label={t("workload.health.port")}
                inputMode="numeric"
                className="w-32"
                error={errors.port ? t("workload.health.portInvalid") : undefined}
                {...form.register("port", { validate: (value) => inRange(value, healthRange.port) })}
              />
            ) : null}
          </div>
          <div className="flex flex-wrap items-start gap-3">
            {NUMBER_FIELDS.map((field) => (
              <TextField
                key={field}
                label={t(`workload.health.${field}`)}
                inputMode="numeric"
                className="w-40"
                error={
                  errors[field]
                    ? t("workload.rangeInvalid", { min: healthRange[field][0], max: healthRange[field][1] })
                    : undefined
                }
                {...form.register(field, { validate: (value) => inRange(value, healthRange[field]) })}
              />
            ))}
          </div>
        </>
      )}
    </div>
  );
}

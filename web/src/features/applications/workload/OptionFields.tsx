import type { UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { Checkbox, TextAreaField, TextField } from "@/shared/ui";

import { optionsRange } from "./optionsForm";
import { inRange, type WorkloadForm } from "./workloadForm";

export function OptionFields({ form }: { form: UseFormReturn<WorkloadForm> }) {
  const { t } = useTranslation("applications");
  const errors = form.formState.errors;
  const range = (key: keyof typeof optionsRange) =>
    t("workload.rangeInvalid", { min: optionsRange[key][0], max: optionsRange[key][1] });

  return (
    <details>
      <summary className="cursor-pointer text-[13px] font-medium text-muted hover:text-text">{t("options.title")}</summary>
      <div className="mt-4 flex flex-col gap-4">
        <div className="flex flex-wrap gap-x-5 gap-y-2">
          <Checkbox label={t("options.runInit")} {...form.register("runInit")} />
          <Checkbox label={t("options.gpus")} {...form.register("gpus")} />
        </div>
        <div className="flex flex-wrap items-start gap-3">
          <TextField
            label={t("options.shmSize")}
            inputMode="numeric"
            placeholder="64"
            className="w-52"
            error={errors.shmSize ? range("shmSize") : undefined}
            {...form.register("shmSize", { validate: (value) => inRange(value, optionsRange.shmSize, true) })}
          />
          <TextField
            label={t("options.nofile")}
            inputMode="numeric"
            placeholder={t("options.dockerDefault")}
            className="w-52"
            error={errors.nofile ? range("nofile") : undefined}
            {...form.register("nofile", { validate: (value) => inRange(value, optionsRange.nofile, true) })}
          />
        </div>
        <TextAreaField
          label={t("options.extraHosts")}
          hint={t("options.extraHostsHint")}
          placeholder="db.internal:10.0.0.5"
          rows={2}
          {...form.register("extraHosts")}
        />
        <div className="grid gap-3 md:grid-cols-2">
          <TextField
            label={t("options.capAdd")}
            hint={t("options.capAddHint")}
            placeholder="NET_ADMIN"
            spellCheck={false}
            {...form.register("capAdd")}
          />
          <TextField
            label={t("options.capDrop")}
            hint={t("options.capDropHint")}
            placeholder="ALL"
            spellCheck={false}
            {...form.register("capDrop")}
          />
        </div>
      </div>
    </details>
  );
}

import { useForm, useWatch } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { presetOf, ScheduleFields, scheduleOf, type ScheduleValues } from "@/shared/schedule";
import { Button, Checkbox, InlineAlert, TextField } from "@/shared/ui";

import { CLEANUP_SCOPES, useSaveCleanup, type CleanupOverview, type CleanupScope, type CleanupSettings } from "./api";

const MIN_PERCENT = 50;
const MAX_PERCENT = 99;

interface FormValues extends ScheduleValues {
  enabled: boolean;
  scopes: CleanupScope[];
  diskPercent: string;
  cleanWhenFull: boolean;
}

function toForm(overview: CleanupOverview): FormValues {
  return {
    enabled: overview.enabled,
    preset: presetOf(overview.schedule),
    schedule: overview.schedule,
    timezone: overview.timezone,
    scopes: overview.scopes,
    diskPercent: String(overview.disk_percent),
    cleanWhenFull: overview.clean_when_full,
  };
}

function toRequest(values: FormValues): CleanupSettings {
  return {
    enabled: values.enabled,
    schedule: scheduleOf(values),
    timezone: values.timezone.trim(),
    scopes: values.scopes,
    disk_percent: Number(values.diskPercent),
    clean_when_full: values.cleanWhenFull,
  };
}

function validPercent(value: string): boolean {
  return /^\d{2}$/.test(value.trim()) && Number(value) >= MIN_PERCENT && Number(value) <= MAX_PERCENT;
}

export function CleanupForm({ overview }: { overview: CleanupOverview }) {
  const { t } = useTranslation("settings");
  const save = useSaveCleanup();
  const form = useForm<FormValues>({ defaultValues: toForm(overview) });
  const scopes = useWatch({ control: form.control, name: "scopes" });
  const percentError = form.formState.errors.diskPercent;
  const onSubmit = form.handleSubmit((values) =>
    save.mutate(toRequest(values), { onSuccess: (saved) => form.reset(toForm(saved)) }),
  );

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <Checkbox className="w-fit" label={t("cleanup.enabled")} {...form.register("enabled")} />
      <ScheduleFields control={form.control} register={form.register} />
      <fieldset className="flex flex-col items-start gap-2.5 border-t border-border pt-4">
        <legend className="sr-only">{t("cleanup.what")}</legend>
        <p aria-hidden className="text-[13px] font-medium text-muted">{t("cleanup.what")}</p>
        {CLEANUP_SCOPES.map((scope) => (
          <Checkbox key={scope} value={scope} label={t(`cleanup.scopes.${scope}`)} {...form.register("scopes")} />
        ))}
      </fieldset>
      {scopes.includes("volumes") ? <InlineAlert tone="info">{t("cleanup.volumesNote")}</InlineAlert> : null}
      <div className="flex flex-col items-start gap-4 border-t border-border pt-4">
        <TextField
          label={t("cleanup.diskPercent")}
          hint={t("cleanup.diskPercentHint")}
          inputMode="numeric"
          className="max-w-sm"
          error={percentError ? t("cleanup.diskPercentInvalid", { min: MIN_PERCENT, max: MAX_PERCENT }) : undefined}
          {...form.register("diskPercent", { validate: validPercent })}
        />
        <Checkbox label={t("cleanup.cleanWhenFull")} {...form.register("cleanWhenFull")} />
      </div>
      <div className="flex justify-end">
        <Button type="submit" busy={save.isPending} disabled={!form.formState.isDirty}>
          {t("cleanup.save")}
        </Button>
      </div>
    </form>
  );
}

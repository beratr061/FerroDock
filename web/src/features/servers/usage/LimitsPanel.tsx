import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { PANEL } from "@/shared/servers";
import { Button, Checkbox, InlineAlert, TextField } from "@/shared/ui";

import { useSaveMonitoring, type MonitoringSettings } from "./api";
import { MAX_PERCENT, MIN_PERCENT, toForm, toRequest, validLimit, type LimitsForm } from "./limitsForm";

export function LimitsPanel({ server, settings }: { server: string; settings: MonitoringSettings }) {
  const { t } = useTranslation("servers");
  const save = useSaveMonitoring(server);
  const form = useForm<LimitsForm>({ defaultValues: toForm(settings) });
  const limits = server === PANEL ? (["cpu", "memory"] as const) : (["cpu", "memory", "disk"] as const);
  const onSubmit = form.handleSubmit((values) =>
    save.mutate(toRequest(values), { onSuccess: () => form.reset(values) }),
  );
  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("usage.limits.title")}</h2>
        <p className="max-w-2xl text-muted">{t("usage.limits.description")}</p>
      </header>
      <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
        {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
        <Checkbox className="w-fit" label={t("usage.limits.enabled")} {...form.register("enabled")} />
        <div className="grid gap-4 sm:grid-cols-3">
          {limits.map((limit) => (
            <TextField
              key={limit}
              label={t(`usage.limits.${limit}`)}
              inputMode="numeric"
              error={form.formState.errors[limit] ? t("usage.limits.invalid", { min: MIN_PERCENT, max: MAX_PERCENT }) : undefined}
              {...form.register(limit, { validate: validLimit })}
            />
          ))}
        </div>
        <p className="text-[13px] text-subtle">{t(server === PANEL ? "usage.limits.panelDisk" : "usage.limits.hint")}</p>
        <div className="flex justify-end">
          <Button type="submit" busy={save.isPending} disabled={!form.formState.isDirty}>
            {t("usage.limits.save")}
          </Button>
        </div>
      </form>
    </section>
  );
}

import { useQuery } from "@tanstack/react-query";
import { useForm, type UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, Checkbox, InlineAlert, TextField } from "@/shared/ui";

import type { Application } from "../api";
import { isCompose } from "../sourceForm";
import { previewSettingsQuery, useSavePreviewSettings, type PreviewSettings } from "./api";
import { MAX_PORT, MAX_PREVIEWS, toForm, toRequest, validLimit, validPattern, validPort, type PreviewForm } from "./previewForm";

function Fields({ form, compose }: { form: UseFormReturn<PreviewForm>; compose: boolean }) {
  const { t } = useTranslation("applications");
  const errors = form.formState.errors;
  return (
    <>
      <TextField
        label={t("previews.hostPattern")}
        hint={t("previews.hostPatternHint", { pr: "{{pr}}", app: "{{app}}" })}
        placeholder="pr-{{pr}}.example.com"
        spellCheck={false}
        error={errors.hostPattern ? t("previews.hostPatternInvalid", { pr: "{{pr}}" }) : undefined}
        {...form.register("hostPattern", { validate: validPattern })}
      />
      <div className="grid gap-4 md:grid-cols-2">
        {compose ? (
          <TextField
            label={t("previews.service")}
            placeholder="web"
            spellCheck={false}
            error={errors.service ? t("validation.required", { ns: "auth" }) : undefined}
            {...form.register("service", { required: true })}
          />
        ) : null}
        <TextField
          label={t("previews.port")}
          inputMode="numeric"
          error={errors.port ? t("workload.rangeInvalid", { min: 1, max: MAX_PORT }) : undefined}
          {...form.register("port", { validate: validPort })}
        />
        <TextField
          label={t("previews.limit")}
          hint={t("previews.limitHint")}
          inputMode="numeric"
          error={errors.limit ? t("workload.rangeInvalid", { min: 1, max: MAX_PREVIEWS }) : undefined}
          {...form.register("limit", { validate: validLimit })}
        />
        <TextField
          label={t("previews.label")}
          hint={t("previews.labelHint")}
          placeholder="preview"
          {...form.register("label", { maxLength: 100 })}
        />
      </div>
      <Checkbox label={t("previews.https")} {...form.register("https")} />
    </>
  );
}

function Editor({ application, settings }: { application: Application; settings: PreviewSettings }) {
  const { t } = useTranslation("applications");
  const save = useSavePreviewSettings(application.id);
  const form = useForm<PreviewForm>({ defaultValues: toForm(settings) });
  const onSubmit = form.handleSubmit((values) =>
    save.mutate(toRequest(values), { onSuccess: (saved) => form.reset(toForm(saved)) }),
  );

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <Checkbox label={t("previews.enabled")} {...form.register("enabled")} />
      <Fields form={form} compose={isCompose(application)} />
      <div className="flex justify-end">
        <Button type="submit" busy={save.isPending} disabled={!form.formState.isDirty}>
          {t("previews.save")}
        </Button>
      </div>
    </form>
  );
}

export function PreviewSettingsPanel({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const settings = useQuery(previewSettingsQuery(application.id));
  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("previews.settingsTitle")}</h2>
        <p className="max-w-2xl text-muted">{t("previews.settingsDescription")}</p>
      </header>
      {settings.isError ? <InlineAlert tone="danger">{errorMessage(settings.error, t)}</InlineAlert> : null}
      {settings.data ? <Editor application={application} settings={settings.data} /> : null}
    </section>
  );
}

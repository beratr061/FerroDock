import { PathIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useForm, type UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, SelectField, TextAreaField, TextField } from "@/shared/ui";

import type { Application } from "../api";
import { isCompose } from "../sourceForm";
import { deploySettingsQuery, useSaveDeploySettings, type DeploySettings } from "./api";
import {
  MAX_DRAIN_SECONDS,
  MAX_KEPT_IMAGES,
  toForm,
  toRequest,
  validDrain,
  validKeptImages,
  type DeliveryForm,
  type DeployTrigger,
} from "./deliveryForm";

const TRIGGERS: DeployTrigger[] = ["push", "tag", "manual"];

function CommandFields({ form }: { form: UseFormReturn<DeliveryForm> }) {
  const { t } = useTranslation("applications");
  const { drain: drainError, keptImages: keptError } = form.formState.errors;
  return (
    <>
      <TextAreaField
        label={t("delivery.preDeploy")}
        hint={t("delivery.preDeployHint")}
        placeholder="npm run migrate"
        rows={2}
        {...form.register("preDeploy")}
      />
      <TextAreaField
        label={t("delivery.postDeploy")}
        hint={t("delivery.postDeployHint")}
        rows={2}
        {...form.register("postDeploy")}
      />
      <TextField
        label={t("delivery.drain")}
        hint={t("delivery.drainHint")}
        inputMode="numeric"
        className="max-w-sm"
        error={drainError ? t("workload.rangeInvalid", { min: 0, max: MAX_DRAIN_SECONDS }) : undefined}
        {...form.register("drain", { validate: validDrain })}
      />
      <TextField
        label={t("delivery.keptImages")}
        hint={t("delivery.keptImagesHint")}
        inputMode="numeric"
        className="max-w-sm"
        error={keptError ? t("workload.rangeInvalid", { min: 1, max: MAX_KEPT_IMAGES }) : undefined}
        {...form.register("keptImages", { validate: validKeptImages })}
      />
    </>
  );
}

function TriggerFields({ form }: { form: UseFormReturn<DeliveryForm> }) {
  const { t } = useTranslation("applications");
  const trigger = form.watch("trigger");
  return (
    <>
      <div className="grid gap-4 md:grid-cols-2">
        <SelectField
          label={t("delivery.trigger")}
          options={TRIGGERS.map((value) => ({ value, label: t(`delivery.triggers.${value}`) }))}
          {...form.register("trigger")}
        />
        {trigger === "tag" ? (
          <TextField
            label={t("delivery.tagPattern")}
            hint={t("delivery.tagPatternHint")}
            placeholder="v*"
            spellCheck={false}
            {...form.register("tagPattern")}
          />
        ) : null}
      </div>
      {trigger === "push" ? (
        <TextAreaField
          label={t("delivery.watchPaths")}
          hint={t("delivery.watchPathsHint")}
          placeholder={"apps/web/**\n!**/*.md"}
          rows={3}
          {...form.register("watchPaths")}
        />
      ) : null}
    </>
  );
}

function Editor({ application, settings }: { application: Application; settings: DeploySettings }) {
  const { t } = useTranslation("applications");
  const save = useSaveDeploySettings(application.id);
  const form = useForm<DeliveryForm>({ defaultValues: toForm(settings) });
  const onSubmit = form.handleSubmit((values) =>
    save.mutate(toRequest(values), { onSuccess: (saved) => form.reset(toForm(saved)) }),
  );

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      {application.source.kind === "git" ? <TriggerFields form={form} /> : null}
      {isCompose(application) ? null : <CommandFields form={form} />}
      <div className="flex justify-end">
        <Button type="submit" busy={save.isPending} disabled={!form.formState.isDirty}>
          {t("delivery.save")}
        </Button>
      </div>
    </form>
  );
}

export function DeliveryPanel({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const settings = useQuery(deploySettingsQuery(application.id));

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="flex items-center gap-2 text-lg text-text">
          <PathIcon size={18} aria-hidden />
          {t("delivery.title")}
        </h2>
        <p className="max-w-2xl text-muted">{t("delivery.description")}</p>
      </header>
      {settings.isError ? <InlineAlert tone="danger">{errorMessage(settings.error, t)}</InlineAlert> : null}
      {settings.data ? <Editor application={application} settings={settings.data} /> : null}
    </section>
  );
}

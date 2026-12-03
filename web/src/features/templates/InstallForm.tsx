import { ArrowSquareOutIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { ServerSelect } from "@/shared/servers";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { templateQuery, useInstallTemplate, type TemplateDetail } from "./api";
import { AddressFields, SettingFields } from "./InstallFields";
import { installValues, toInstallRequest, type InstallValues } from "./request";

function Summary({ detail }: { detail: TemplateDetail }) {
  const { t } = useTranslation("applications");
  return (
    <header className="flex flex-col gap-2">
      <h2 className="text-lg text-text">{detail.template.name}</h2>
      <p className="max-w-2xl text-muted">{detail.template.slogan}</p>
      {detail.template.documentation ? (
        <a
          href={detail.template.documentation}
          target="_blank"
          rel="noreferrer noopener"
          className="inline-flex w-fit items-center gap-1.5 text-text hover:underline"
        >
          {t("templates.documentation")}
          <ArrowSquareOutIcon size={14} aria-hidden className="text-subtle" />
        </a>
      ) : null}
      {detail.wants_host_access ? <InlineAlert tone="warning">{t("templates.hostAccess")}</InlineAlert> : null}
    </header>
  );
}

function Form({ detail, environmentId }: { detail: TemplateDetail; environmentId: string }) {
  const { t } = useTranslation("applications");
  const navigate = useNavigate();
  const install = useInstallTemplate(environmentId);
  const form = useForm<InstallValues>({ defaultValues: installValues(detail) });
  const onSubmit = form.handleSubmit((values) =>
    install.mutate(toInstallRequest(detail.template.id, values), {
      onSuccess: ({ id }) => void navigate({ to: "/applications/$applicationId", params: { applicationId: id } }),
    }),
  );

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      {install.isError ? <InlineAlert tone="danger">{errorMessage(install.error, t)}</InlineAlert> : null}
      <div className="grid gap-4 md:grid-cols-2">
        <TextField
          label={t("fields.name")}
          error={form.formState.errors.name ? t("validation.required", { ns: "auth" }) : undefined}
          {...form.register("name", { required: true, maxLength: 100 })}
        />
        <ServerSelect {...form.register("serverId")} />
      </div>
      <AddressFields form={form} detail={detail} />
      <SettingFields form={form} detail={detail} />
      <details className="border-t border-border pt-4">
        <summary className="cursor-pointer font-medium text-text">{t("templates.compose")}</summary>
        <pre className="mt-3 max-h-96 overflow-auto rounded-control border border-border bg-surface-raised p-3 font-mono text-[12px] text-text">
          {detail.compose}
        </pre>
      </details>
      <div className="flex justify-end">
        <Button type="submit" busy={install.isPending}>
          {t("templates.install")}
        </Button>
      </div>
    </form>
  );
}

export function InstallForm({ templateId, environmentId }: { templateId: string; environmentId: string }) {
  const { t } = useTranslation("applications");
  const template = useQuery(templateQuery(templateId));
  if (template.isError) {
    return <InlineAlert tone="danger">{errorMessage(template.error, t)}</InlineAlert>;
  }
  if (template.isPending) {
    return <div aria-hidden className="skeleton h-64" />;
  }
  return (
    <div className="flex flex-col gap-4">
      <Summary detail={template.data} />
      <Form key={templateId} detail={template.data} environmentId={environmentId} />
    </div>
  );
}

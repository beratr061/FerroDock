import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, Checkbox, InlineAlert, TextField } from "@/shared/ui";

import { composeContentQuery, useDeleteApplication, useUpdateApplication, type Application } from "./api";
import { sourceValues, toSourceRequest, type SourceFormValues } from "./sourceForm";
import { SourceFields } from "./SourceFields";

type FormValues = SourceFormValues & { name: string; description: string };

function EditForm({ application, composeContent }: { application: Application; composeContent?: string | undefined }) {
  const { t } = useTranslation("applications");
  const update = useUpdateApplication(application.id);
  const form = useForm<FormValues>({
    values: { ...sourceValues(application, composeContent), name: application.name, description: application.description },
  });
  const onSubmit = form.handleSubmit((values) => {
    const body = {
      name: values.name,
      description: values.description,
      source: toSourceRequest(values),
      strategy: values.strategy,
    };
    update.mutate(body, { onSuccess: () => form.reset(values) });
  });

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-4 p-4">
      {update.isError ? <InlineAlert tone="danger">{errorMessage(update.error, t)}</InlineAlert> : null}
      <div className="grid gap-4 md:grid-cols-[1fr_2fr]">
        <TextField
          label={t("fields.name")}
          error={form.formState.errors.name ? t("validation.required", { ns: "auth" }) : undefined}
          {...form.register("name", { required: true, maxLength: 100 })}
        />
        <TextField label={t("fields.description")} {...form.register("description", { maxLength: 500 })} />
      </div>
      <SourceFields form={form} applicationId={application.id} />
      <div className="flex justify-end">
        <Button type="submit" busy={update.isPending} disabled={!form.formState.isDirty}>
          {t("save")}
        </Button>
      </div>
    </form>
  );
}

function StoredComposeForm({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const stored = useQuery(composeContentQuery(application.id));
  if (stored.isError) {
    return (
      <div className="p-4">
        <InlineAlert tone="danger">{errorMessage(stored.error, t)}</InlineAlert>
      </div>
    );
  }
  return stored.data ? (
    <EditForm application={application} composeContent={stored.data.content} />
  ) : (
    <div aria-hidden className="skeleton m-4 h-40" />
  );
}

function DeleteApplication({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const remove = useDeleteApplication(application.id);
  const navigate = useNavigate();
  const [confirming, setConfirming] = useState(false);
  const [removeData, setRemoveData] = useState(false);
  const onDelete = (): void =>
    remove.mutate(removeData, {
      onSuccess: () => void navigate({ to: "/projects/$projectId", params: { projectId: application.project_id } }),
    });

  return (
    <div className="flex flex-col gap-3 border-t border-border p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex max-w-xl flex-col gap-1">
          <p className="font-medium text-text">{t("delete.title")}</p>
          <p className="text-muted">{t("delete.description")}</p>
        </div>
        {confirming ? null : (
          <Button variant="danger" onClick={() => setConfirming(true)}>
            {t("delete.action")}
          </Button>
        )}
      </div>
      {confirming ? (
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-3">
          <Checkbox label={t("delete.removeData")} checked={removeData} onChange={(event) => setRemoveData(event.target.checked)} />
          <div className="flex gap-2">
            <Button variant="ghost" onClick={() => setConfirming(false)}>
              {t("actions.cancel", { ns: "common" })}
            </Button>
            <Button variant="danger" busy={remove.isPending} onClick={onDelete}>
              {removeData ? t("delete.confirmWithData") : t("delete.confirm")}
            </Button>
          </div>
        </div>
      ) : null}
      {remove.isError ? <p className="text-[13px] text-danger">{errorMessage(remove.error, t)}</p> : null}
    </div>
  );
}

export function ApplicationSettings({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("settings")}</h2>
      <div className="rounded-panel border border-border bg-surface">
        {application.source.kind === "compose" ? <StoredComposeForm application={application} /> : <EditForm application={application} />}
        <DeleteApplication application={application} />
      </div>
    </section>
  );
}

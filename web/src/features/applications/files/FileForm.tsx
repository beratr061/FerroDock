import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextAreaField, TextField } from "@/shared/ui";

import { useSaveFile } from "./api";

export interface FileDraft {
  path: string;
  content: string;
}

interface FileFormProps {
  applicationId: string;
  draft: FileDraft;
  existing: boolean;
  onDone: () => void;
}

export function FileForm({ applicationId, draft, existing, onDone }: FileFormProps) {
  const { t } = useTranslation("applications");
  const save = useSaveFile(applicationId);
  const form = useForm<FileDraft>({ defaultValues: draft });
  const onSubmit = form.handleSubmit((values) => save.mutate(values, { onSuccess: onDone }));

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 border-b border-border p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <TextField
        label={t("files.path")}
        placeholder="/etc/app/config.yml"
        readOnly={existing}
        spellCheck={false}
        error={form.formState.errors.path ? t("files.pathInvalid") : undefined}
        {...form.register("path", { required: true, pattern: /^\s*\/\S/ })}
      />
      <TextAreaField label={t("files.content")} rows={12} {...form.register("content")} />
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onDone}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={save.isPending}>
          {t("files.save")}
        </Button>
      </div>
    </form>
  );
}

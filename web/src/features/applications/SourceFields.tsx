import { useTranslation } from "@/shared/i18n";
import { SegmentedControl, SelectField, TextField } from "@/shared/ui";

import { GitFields } from "./build/GitFields";
import { ComposeFields } from "./ComposeFields";
import type { SourceForm, SourceKind } from "./sourceForm";

export function SourceFields({ form, applicationId }: { form: SourceForm; applicationId?: string }) {
  const { t } = useTranslation("applications");
  const { register, watch, setValue, formState } = form;
  const kind = watch("kind");
  const required = t("validation.required", { ns: "auth" });

  return (
    <div className="flex flex-col gap-4">
      <SegmentedControl<SourceKind>
        label={t("source.label")}
        value={kind}
        segments={[
          { value: "git", label: t("source.git") },
          { value: "image", label: t("source.image") },
          { value: "compose", label: t("source.compose") },
        ]}
        onChange={(value) => setValue("kind", value, { shouldDirty: true })}
      />
      {kind === "image" ? (
        <TextField
          label={t("fields.image")}
          placeholder="ghcr.io/acme/web:1.4.2"
          spellCheck={false}
          error={formState.errors.image ? required : undefined}
          {...register("image", { required: true })}
        />
      ) : null}
      {kind === "compose" ? <ComposeFields form={form} /> : null}
      {kind === "git" ? <GitFields form={form} applicationId={applicationId} /> : null}
      {kind === "compose" || (kind === "git" && watch("buildKind") === "compose") ? null : (
        <SelectField
          label={t("fields.strategy")}
          className="md:max-w-xs"
          options={[
            { value: "recreate", label: t("strategy.recreate") },
            { value: "blue_green", label: t("strategy.blue_green") },
          ]}
          {...register("strategy")}
        />
      )}
    </div>
  );
}

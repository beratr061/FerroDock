import { useTranslation } from "@/shared/i18n";
import { Checkbox, SelectField, TextField } from "@/shared/ui";

import type { BuildKind } from "../api";
import { DETECTING_BUILDERS, type SourceForm } from "../sourceForm";
import { BuildDetection } from "./BuildDetection";

const BUILD_KINDS: BuildKind[] = ["dockerfile", "railpack", "nixpacks", "static", "compose"];
const PATH_PLACEHOLDERS: Partial<Record<BuildKind, string>> = {
  dockerfile: "Dockerfile",
  compose: "docker-compose.yml",
  static: "dist",
};

function BuildFields({ form }: { form: SourceForm }) {
  const { t } = useTranslation("applications");
  const { register, watch } = form;
  const kind = watch("buildKind");

  return (
    <>
      <div className="grid gap-4 md:grid-cols-2">
        <SelectField
          label={t("fields.buildKind")}
          options={BUILD_KINDS.map((value) => ({ value, label: t(`build.${value}`) }))}
          {...register("buildKind", { onChange: () => form.setValue("buildPath", "", { shouldDirty: true }) })}
        />
        {DETECTING_BUILDERS.includes(kind) ? null : (
          <TextField
            label={kind === "static" ? t("fields.publishDirectory") : t("fields.buildPath")}
            placeholder={PATH_PLACEHOLDERS[kind]}
            spellCheck={false}
            {...register("buildPath")}
          />
        )}
        {kind === "compose" ? null : (
          <TextField
            label={t("fields.buildContext")}
            placeholder="apps/web"
            hint={t("fields.buildContextHint")}
            spellCheck={false}
            {...register("buildContext")}
          />
        )}
        {kind === "dockerfile" ? (
          <TextField
            label={t("fields.target")}
            placeholder="production"
            hint={t("fields.targetHint")}
            spellCheck={false}
            {...register("target", { pattern: /^\s*[A-Za-z0-9][A-Za-z0-9_.-]*\s*$/ })}
            error={form.formState.errors.target ? t("build.targetInvalid") : undefined}
          />
        ) : null}
      </div>
      <p className="max-w-2xl text-[13px] text-subtle">{t(`build.hints.${kind}`)}</p>
      <div className="flex flex-col gap-2">
        {kind === "static" ? <Checkbox label={t("build.spa")} {...register("spa")} /> : null}
        {kind === "compose" ? <Checkbox label={t("build.isolated")} {...register("isolated")} /> : null}
        <Checkbox label={t("build.submodules")} {...register("submodules")} />
      </div>
    </>
  );
}

export function GitFields({ form, applicationId }: { form: SourceForm; applicationId: string | undefined }) {
  const { t } = useTranslation("applications");
  const { register, formState } = form;

  return (
    <>
      <div className="grid gap-4 md:grid-cols-[2fr_1fr]">
        <TextField
          label={t("fields.url")}
          placeholder="git@github.com:acme/web.git"
          hint={t("fields.urlHint")}
          spellCheck={false}
          error={formState.errors.url ? t("validation.required", { ns: "auth" }) : undefined}
          {...register("url", { required: true })}
        />
        <TextField label={t("fields.branch")} placeholder="main" spellCheck={false} {...register("branch")} />
      </div>
      <BuildDetection form={form} applicationId={applicationId} />
      <BuildFields form={form} />
    </>
  );
}

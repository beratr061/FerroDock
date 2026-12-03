import { useTranslation } from "@/shared/i18n";
import { Checkbox, TextAreaField } from "@/shared/ui";

import type { SourceForm } from "./sourceForm";

const EXAMPLE = "services:\n  web:\n    image: nginx:alpine";

export function ComposeFields({ form }: { form: SourceForm }) {
  const { t } = useTranslation("applications");
  const { register, formState } = form;
  return (
    <>
      <TextAreaField
        label={t("fields.composeContent")}
        hint={t("fields.composeContentHint")}
        rows={16}
        placeholder={EXAMPLE}
        {...register("composeContent", { required: true })}
      />
      {formState.errors.composeContent ? (
        <p className="text-[13px] text-danger">{t("validation.required", { ns: "auth" })}</p>
      ) : null}
      <Checkbox label={t("build.isolated")} {...register("isolated")} />
    </>
  );
}

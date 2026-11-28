import { useWatch, type Control, type UseFormRegister } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { Checkbox } from "@/shared/ui";

import type { DomainFormValues } from "./formValues";

interface DomainOptionFieldsProps {
  control: Control<DomainFormValues>;
  register: UseFormRegister<DomainFormValues>;
  editing: boolean;
}

export function DomainOptionFields({ control, register, editing }: DomainOptionFieldsProps) {
  const { t } = useTranslation("applications");
  const [https, path] = useWatch({ control, name: ["https", "path"] });
  const hasPath = path.trim() !== "";

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-x-5 gap-y-2">
        <Checkbox label={t("domains.https")} {...register("https")} />
        <Checkbox label={t("domains.protect")} {...register("protect")} />
        <Checkbox label={t("domains.redirectWww")} {...register("redirectWww")} />
        {hasPath ? <Checkbox label={t("domains.stripPrefix")} {...register("stripPrefix")} /> : null}
        {https ? <Checkbox label={t("domains.externalCertificate")} {...register("externalCertificate")} /> : null}
        {editing ? <Checkbox label={t("domains.enabled")} {...register("enabled")} /> : null}
      </div>
      <p className="max-w-2xl text-[13px] text-subtle">{t("domains.optionsHint")}</p>
    </div>
  );
}

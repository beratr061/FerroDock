import type { UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { Checkbox, TextField } from "@/shared/ui";

import type { TemplateDetail } from "./api";
import type { InstallValues } from "./request";

interface FieldsProps {
  form: UseFormReturn<InstallValues>;
  detail: TemplateDetail;
}

function validPort(value: string): boolean {
  return /^\d{1,5}$/.test(value) && Number(value) >= 1 && Number(value) <= 65_535;
}

export function AddressFields({ form, detail }: FieldsProps) {
  const { t } = useTranslation("applications");
  const { register, formState } = form;
  if (detail.addresses.length === 0) {
    return null;
  }
  return (
    <fieldset className="flex flex-col gap-3 border-t border-border pt-4">
      <legend className="sr-only">{t("templates.addresses")}</legend>
      <p className="font-medium text-text">{t("templates.addresses")}</p>
      <p className="text-[13px] text-subtle">{t("templates.addressesHint")}</p>
      {detail.addresses.map((address, index) => (
        <div key={`${address.service}:${address.port ?? ""}:${address.path}`} className="grid items-end gap-3 md:grid-cols-[1fr_8rem_auto]">
          <TextField
            label={`${address.service}${address.path}`}
            placeholder={t("templates.automatic")}
            spellCheck={false}
            {...register(`addresses.${index}.host`)}
          />
          <TextField
            label={t("domains.port")}
            inputMode="numeric"
            error={formState.errors.addresses?.[index]?.port ? t("domains.portInvalid") : undefined}
            {...register(`addresses.${index}.port`, { validate: validPort })}
          />
          <Checkbox className="h-9" label="HTTPS" {...register(`addresses.${index}.https`)} />
        </div>
      ))}
    </fieldset>
  );
}

export function SettingFields({ form, detail }: FieldsProps) {
  const { t } = useTranslation("applications");
  const { register, formState } = form;
  if (detail.settings.length === 0) {
    return null;
  }
  return (
    <fieldset className="flex flex-col gap-3 border-t border-border pt-4">
      <legend className="sr-only">{t("templates.settings")}</legend>
      <p className="font-medium text-text">{t("templates.settings")}</p>
      <p className="text-[13px] text-subtle">{t("templates.settingsHint")}</p>
      <div className="grid gap-3 md:grid-cols-2">
        {detail.settings.map((setting, index) => (
          <TextField
            key={setting.key}
            label={setting.required ? `${setting.key} *` : setting.key}
            placeholder={setting.default ?? undefined}
            spellCheck={false}
            autoComplete="off"
            error={formState.errors.settings?.[index]?.value ? t("validation.required", { ns: "auth" }) : undefined}
            {...register(`settings.${index}.value`, { required: setting.required && !setting.default })}
          />
        ))}
      </div>
    </fieldset>
  );
}

import type { UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { Checkbox, TextField } from "@/shared/ui";

import type { ChannelKind } from "./api";
import { OPTIONAL_SECRET_KINDS, type ChannelForm } from "./channelForm";

interface SecretFieldProps {
  form: UseFormReturn<ChannelForm>;
  kind: ChannelKind;
  stored: boolean;
}

export function SecretField({ form, kind, stored }: SecretFieldProps) {
  const { t } = useTranslation("settings");
  const optional = OPTIONAL_SECRET_KINDS.includes(kind);
  return (
    <div className="flex flex-col items-start gap-3">
      <TextField
        label={t(`notifications.secret.${kind}`)}
        hint={t(stored ? "notifications.secretStored" : `notifications.secretHint.${kind}`)}
        type="password"
        autoComplete="new-password"
        className="w-full"
        error={form.formState.errors.secret ? t("validation.required", { ns: "auth" }) : undefined}
        {...form.register("secret", { required: !optional && !stored })}
      />
      {stored && optional ? (
        <Checkbox label={t("notifications.clearSecret")} {...form.register("clearSecret")} />
      ) : null}
    </div>
  );
}

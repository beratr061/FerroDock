import type { UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { SelectField, TextField } from "@/shared/ui";

import type { ChannelKind } from "./api";
import type { ChannelForm } from "./channelForm";

type TextKey = "chatId" | "threadId" | "server" | "topic" | "url" | "host" | "port" | "username" | "from" | "to";

interface Field {
  name: TextKey;
  placeholder?: string;
  optional?: boolean;
}

const FIELDS: Record<ChannelKind, Field[]> = {
  slack: [],
  discord: [],
  telegram: [{ name: "chatId", placeholder: "-1001234567890" }, { name: "threadId", optional: true }],
  ntfy: [{ name: "server", placeholder: "https://ntfy.sh" }, { name: "topic" }],
  gotify: [{ name: "server", placeholder: "https://gotify.example.com" }],
  webhook: [{ name: "url", placeholder: "https://example.com/hooks/ferrodock" }],
  email: [
    { name: "host", placeholder: "smtp.example.com" },
    { name: "port" },
    { name: "username", optional: true },
    { name: "from", placeholder: "FerroDock <panel@example.com>" },
    { name: "to", placeholder: "ops@example.com" },
  ],
};

export function KindFields({ form, kind }: { form: UseFormReturn<ChannelForm>; kind: ChannelKind }) {
  const { t } = useTranslation("settings");
  const errors = form.formState.errors;
  if (FIELDS[kind].length === 0) {
    return null;
  }
  return (
    <div className="grid items-start gap-4 md:grid-cols-2">
      {FIELDS[kind].map(({ name, placeholder, optional }) => (
        <TextField
          key={name}
          label={t(`notifications.fields.${name}`)}
          placeholder={placeholder}
          spellCheck={false}
          autoComplete="off"
          error={errors[name] ? t("validation.required", { ns: "auth" }) : undefined}
          {...form.register(name, { required: !optional })}
        />
      ))}
      {kind === "email" ? (
        <SelectField
          label={t("notifications.fields.security")}
          options={["starttls", "tls", "none"].map((value) => ({ value, label: t(`notifications.security.${value}`) }))}
          {...form.register("security")}
        />
      ) : null}
    </div>
  );
}

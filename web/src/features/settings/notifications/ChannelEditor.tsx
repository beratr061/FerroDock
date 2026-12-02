import { useForm, useWatch } from "react-hook-form";

import { languages, useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, Checkbox, InlineAlert, SelectField, TextField } from "@/shared/ui";

import { useSaveChannel, type Channel } from "./api";
import { CHANNEL_KINDS, toForm, toRequest, type ChannelForm } from "./channelForm";
import { EventFields } from "./EventFields";
import { KindFields } from "./KindFields";
import { SecretField } from "./SecretField";

export function ChannelEditor({ channel, onDone }: { channel: Channel | null; onDone: () => void }) {
  const { t, i18n } = useTranslation("settings");
  const save = useSaveChannel(channel?.id ?? null);
  const form = useForm<ChannelForm>({ defaultValues: toForm(channel, i18n.language) });
  const kind = useWatch({ control: form.control, name: "kind" });
  const onSubmit = form.handleSubmit((values) => save.mutate(toRequest(values), { onSuccess: onDone }));
  const stored = channel?.has_secret === true && channel.settings.kind === kind;

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 border-b border-border p-4">
      {save.isError ? <InlineAlert tone="danger">{errorMessage(save.error, t)}</InlineAlert> : null}
      <div className="grid items-start gap-4 md:grid-cols-3">
        <SelectField
          label={t("notifications.kind")}
          options={CHANNEL_KINDS.map((value) => ({ value, label: t(`notifications.kinds.${value}`) }))}
          {...form.register("kind")}
        />
        <TextField
          label={t("notifications.name")}
          error={form.formState.errors.name ? t("validation.required", { ns: "auth" }) : undefined}
          {...form.register("name", { required: true, maxLength: 100 })}
        />
        <SelectField
          label={t("notifications.language")}
          options={languages.map(({ code, name }) => ({ value: code, label: name }))}
          {...form.register("language")}
        />
      </div>
      <KindFields form={form} kind={kind} />
      <SecretField form={form} kind={kind} stored={stored} />
      <EventFields form={form} />
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Checkbox label={t("notifications.enabled")} {...form.register("enabled")} />
        <div className="flex gap-2">
          <Button variant="ghost" onClick={onDone}>
            {t("actions.cancel", { ns: "common" })}
          </Button>
          <Button type="submit" busy={save.isPending}>
            {t("notifications.save")}
          </Button>
        </div>
      </div>
    </form>
  );
}

import type { UseFormReturn } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { Checkbox } from "@/shared/ui";

import type { ChannelForm } from "./channelForm";
import { EVENT_GROUPS, eventLabel } from "./events";

export function EventFields({ form }: { form: UseFormReturn<ChannelForm> }) {
  const { t } = useTranslation("settings");
  return (
    <div className="grid gap-5 border-t border-border pt-4 sm:grid-cols-2 xl:grid-cols-4">
      {EVENT_GROUPS.map((group) => (
        <fieldset key={group.key} className="flex flex-col items-start gap-2.5">
          <legend className="mb-2.5 text-[13px] font-medium text-muted">{t(`notifications.groups.${group.key}`)}</legend>
          {group.events.map((event) => (
            <Checkbox key={event} value={event} label={t(eventLabel(event))} {...form.register("events")} />
          ))}
        </fieldset>
      ))}
    </div>
  );
}

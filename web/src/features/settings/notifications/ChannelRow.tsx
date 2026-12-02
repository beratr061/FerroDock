import { useState } from "react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, StatusBadge } from "@/shared/ui";

import { useDeleteChannel, useTestChannel, type Channel } from "./api";

function ChannelState({ channel }: { channel: Channel }) {
  const { t } = useTranslation("settings");
  if (!channel.enabled) {
    return <StatusBadge tone="neutral" label={t("notifications.paused")} />;
  }
  return channel.last_error_code ? <StatusBadge tone="danger" label={t("notifications.failing")} /> : null;
}

function Summary({ channel }: { channel: Channel }) {
  const { t, i18n } = useTranslation("settings");
  const time = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  const sent = channel.last_sent_at
    ? t("notifications.lastSent", { time: time.format(new Date(channel.last_sent_at)) })
    : t("notifications.neverSent");
  return (
    <div className="min-w-0 flex-1 basis-56">
      <div className="flex flex-wrap items-center gap-2">
        <p className="font-medium text-text">{channel.name}</p>
        <ChannelState channel={channel} />
      </div>
      <p className="text-[12px] text-subtle">
        {t(`notifications.kinds.${channel.settings.kind}`)} ·{" "}
        {t("notifications.eventCount", { count: channel.events.length })} · {sent}
      </p>
      {channel.last_error_code ? (
        <p className="text-[13px] text-danger">
          {t(`errors.${channel.last_error_code}`, { defaultValue: channel.last_error_code })}
        </p>
      ) : null}
    </div>
  );
}

export function ChannelRow({ channel, onEdit }: { channel: Channel; onEdit: () => void }) {
  const { t } = useTranslation("settings");
  const test = useTestChannel(channel.id);
  const remove = useDeleteChannel(channel.id);
  const [confirming, setConfirming] = useState(false);
  const failure = test.error ?? remove.error;

  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <Summary channel={channel} />
      <div className="flex flex-wrap gap-2">
        <Button variant="secondary" busy={test.isPending} onClick={() => test.mutate()}>
          {t("notifications.test")}
        </Button>
        <Button variant="ghost" onClick={onEdit}>
          {t("notifications.edit")}
        </Button>
        {confirming ? (
          <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate()}>
            {t("notifications.confirmRemove")}
          </Button>
        ) : (
          <Button variant="ghost" onClick={() => setConfirming(true)}>
            {t("notifications.remove")}
          </Button>
        )}
      </div>
      {test.isSuccess ? <p className="w-full text-[13px] text-success">{t("notifications.testSent")}</p> : null}
      {failure ? <p className="w-full text-[13px] text-danger">{errorMessage(failure, t)}</p> : null}
    </li>
  );
}

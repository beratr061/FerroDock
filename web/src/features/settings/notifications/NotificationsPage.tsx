import { useState } from "react";
import { PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { channelsQuery, type Channel } from "./api";
import { ChannelEditor } from "./ChannelEditor";
import { ChannelRow } from "./ChannelRow";

type Draft = { channel: Channel | null };

function ChannelList({ channels, draft, onDraft }: { channels: Channel[]; draft: Draft | null; onDraft: (draft: Draft | null) => void }) {
  const { t } = useTranslation("settings");
  return (
    <div className="rounded-panel border border-border bg-surface">
      {draft ? (
        <ChannelEditor key={draft.channel?.id ?? "new"} channel={draft.channel} onDone={() => onDraft(null)} />
      ) : null}
      {channels.length === 0 && !draft ? <p className="px-4 py-6 text-muted">{t("notifications.empty")}</p> : null}
      <ul>
        {channels
          .filter((channel) => channel.id !== draft?.channel?.id)
          .map((channel) => (
            <ChannelRow key={channel.id} channel={channel} onEdit={() => onDraft({ channel })} />
          ))}
      </ul>
    </div>
  );
}

export function NotificationsPage() {
  const { t } = useTranslation("settings");
  const channels = useQuery(channelsQuery);
  const [draft, setDraft] = useState<Draft | null>(null);

  return (
    <section className="flex flex-col gap-5">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex max-w-xl flex-col gap-1">
          <h2 className="text-lg text-text">{t("notifications.title")}</h2>
          <p className="text-muted">{t("notifications.description")}</p>
        </div>
        {draft || !channels.data ? null : (
          <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setDraft({ channel: null })}>
            {t("notifications.add")}
          </Button>
        )}
      </header>
      {channels.isError ? <InlineAlert tone="danger">{errorMessage(channels.error, t)}</InlineAlert> : null}
      {channels.isPending ? <div aria-hidden className="skeleton h-16" /> : null}
      {channels.data ? <ChannelList channels={channels.data} draft={draft} onDraft={setDraft} /> : null}
    </section>
  );
}

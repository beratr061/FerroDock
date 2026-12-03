import { useState } from "react";
import { HardDrivesIcon, PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { PANEL, serversQuery } from "@/shared/servers";
import { useMembership } from "@/shared/session";
import { Button, InlineAlert, StatusBadge, type StatusTone } from "@/shared/ui";

import { AddServer } from "./AddServer";
import { sshKeysQuery } from "./keys/api";
import { SshKeysPanel } from "./keys/SshKeysPanel";
import { serverAddress, STATUS_TONES } from "./presentation";

interface ServerLinkProps {
  id: string;
  name: string;
  detail: string;
  tone: StatusTone;
  status: string;
}

function ServerLink({ id, name, detail, tone, status }: ServerLinkProps) {
  return (
    <li className="border-b border-border last:border-b-0">
      <Link
        to="/servers/$serverId"
        params={{ serverId: id }}
        className="flex items-center justify-between gap-3 px-4 py-3 hover:bg-surface-hover"
      >
        <span className="flex min-w-0 items-center gap-3">
          <HardDrivesIcon size={18} aria-hidden className="shrink-0 text-muted" />
          <span className="min-w-0">
            <span className="block truncate font-medium text-text">{name}</span>
            <span className="block truncate font-mono text-[12px] text-subtle">{detail}</span>
          </span>
        </span>
        <StatusBadge tone={tone} label={status} />
      </Link>
    </li>
  );
}

export function ServersPage() {
  const { t } = useTranslation("servers");
  const servers = useQuery(serversQuery);
  const keys = useQuery(sshKeysQuery);
  const ownsPanel = useMembership()?.owns_panel !== false;
  const [adding, setAdding] = useState(false);

  return (
    <div className="flex flex-col gap-8">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl text-text">{t("title")}</h1>
          <p className="text-muted">{t("subtitle")}</p>
        </div>
        {keys.data && !adding ? (
          <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setAdding(true)}>
            {t("add")}
          </Button>
        ) : null}
      </header>
      {keys.data && adding ? <AddServer keys={keys.data} onCancel={() => setAdding(false)} /> : null}
      {servers.isError ? <InlineAlert tone="danger">{errorMessage(servers.error, t)}</InlineAlert> : null}
      <ul className="overflow-hidden rounded-panel border border-border bg-surface">
        {ownsPanel ? (
          <ServerLink id={PANEL} name={t("panel.name")} detail={t("panel.detail")} tone="success" status={t("status.ready")} />
        ) : null}
        {servers.data?.map((server) => (
          <ServerLink
            key={server.id}
            id={server.id}
            name={server.name}
            detail={serverAddress(server)}
            tone={STATUS_TONES[server.status]}
            status={t(`status.${server.status}`)}
          />
        ))}
      </ul>
      {keys.data ? <SshKeysPanel keys={keys.data} /> : null}
    </div>
  );
}

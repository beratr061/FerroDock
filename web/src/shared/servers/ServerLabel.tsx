import { HardDrivesIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "../i18n";
import { serversQuery } from "./api";

export function ServerLabel({ serverId }: { serverId: string | null | undefined }) {
  const { t } = useTranslation("servers");
  const servers = useQuery({ ...serversQuery, enabled: Boolean(serverId) });
  const server = servers.data?.find((candidate) => candidate.id === serverId);
  if (!server) {
    return null;
  }
  return (
    <span className="inline-flex items-center gap-1.5 text-[13px] text-muted">
      <HardDrivesIcon size={14} aria-hidden />
      <span className="sr-only">{t("runsOn")}</span>
      {server.name}
    </span>
  );
}

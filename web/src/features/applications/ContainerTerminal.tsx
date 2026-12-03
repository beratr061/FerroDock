import { TerminalWindowIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { PANEL } from "@/shared/servers";
import { openTerminal } from "@/shared/terminal";
import { Button } from "@/shared/ui";

import { containersQuery, type Application } from "./api";

export function ContainerTerminal({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const containers = useQuery(containersQuery(application.id));
  const running = containers.data?.find((container) => container.running);

  return (
    <Button
      variant="secondary"
      icon={<TerminalWindowIcon size={16} aria-hidden />}
      disabled={!running}
      title={running ? undefined : t("terminal.unavailable")}
      onClick={() => running && openTerminal({ container: running.id, server: application.server_id ?? PANEL }, running.name)}
    >
      {t("terminal.open")}
    </Button>
  );
}

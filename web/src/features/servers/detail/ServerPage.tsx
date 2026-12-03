import { ArrowLeftIcon, TerminalWindowIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { Link, useParams, useRouterState } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { PANEL, serversQuery, type Server } from "@/shared/servers";
import { TasksPanel } from "@/shared/tasks";
import { openTerminal } from "@/shared/terminal";
import { Button, InlineAlert, StatusBadge } from "@/shared/ui";

import { panelTerminalQuery } from "../api";
import { sshKeysQuery, type SshKey } from "../keys/api";
import { serverAddress, STATUS_TONES } from "../presentation";
import { UsagePanel } from "../usage/UsagePanel";
import { ConnectionPanel } from "./ConnectionPanel";
import { ContainersPanel } from "./ContainersPanel";
import { SecurityPanel } from "./SecurityPanel";
import { PanelSettings, ServerSettings } from "./ServerSettings";
import { ServerTabs } from "./ServerTabs";
import { serverTab, type ServerTab } from "./tabs";

interface Subject {
  id: string;
  name: string;
  server: Server | null;
  keys: SshKey[];
  terminalAllowed: boolean;
}

function Header({ subject, owner }: { subject: Subject; owner: boolean }) {
  const { t } = useTranslation("servers");
  const { id, name, server, terminalAllowed } = subject;
  return (
    <header className="flex flex-wrap items-center justify-between gap-3">
      <div className="flex min-w-0 flex-col gap-1">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-xl text-text">{name}</h1>
          {server ? <StatusBadge tone={STATUS_TONES[server.status]} label={t(`status.${server.status}`)} /> : null}
        </div>
        <p className="truncate font-mono text-[12px] text-subtle">{server ? serverAddress(server) : t("panel.detail")}</p>
      </div>
      {owner ? (
        <Button
          variant="secondary"
          icon={<TerminalWindowIcon size={16} aria-hidden />}
          disabled={!terminalAllowed}
          title={terminalAllowed ? undefined : t("terminalOff")}
          onClick={() => openTerminal({ server: id }, name)}
        >
          {t("terminal")}
        </Button>
      ) : null}
    </header>
  );
}

function TabContent({ tab, subject, owner }: { tab: ServerTab; subject: Subject; owner: boolean }) {
  const { t } = useTranslation("servers");
  const { id, server, keys, terminalAllowed } = subject;
  if (tab === "settings") {
    return server ? <ServerSettings key={server.id} server={server} keys={keys} /> : <PanelSettings terminalAllowed={terminalAllowed} />;
  }
  if (tab === "tasks") {
    return (
      <>
        {terminalAllowed ? null : <InlineAlert tone="info">{t("tasksOff")}</InlineAlert>}
        <TasksPanel owner={{ kind: "server", id }} />
      </>
    );
  }
  if (server && !server.host_key_fingerprint) {
    return <p className="text-muted">{t("notConnected")}</p>;
  }
  if (tab === "usage") {
    return <UsagePanel server={id} owner={owner} />;
  }
  return tab === "security" ? <SecurityPanel server={id} /> : <ContainersPanel server={id} />;
}

function usePanelTerminalAllowed(wanted: boolean): boolean {
  return useQuery({ ...panelTerminalQuery, enabled: wanted }).data?.enabled ?? false;
}

function useSubject(id: string): { subject: Subject | null; owner: boolean; error: unknown; pending: boolean } {
  const { t } = useTranslation("servers");
  const servers = useQuery(serversQuery);
  const keys = useQuery(sshKeysQuery);
  const panelTerminal = usePanelTerminalAllowed(id === PANEL && keys.isSuccess);
  const server = servers.data?.find((candidate) => candidate.id === id) ?? null;
  const known = id === PANEL || server !== null;
  const subject = known
    ? {
        id,
        server,
        name: server?.name ?? t("panel.name"),
        keys: keys.data ?? [],
        terminalAllowed: server ? server.terminal_enabled : panelTerminal,
      }
    : null;
  return { subject, owner: keys.isSuccess, error: servers.error, pending: servers.isPending || keys.isPending };
}

function SubjectView({ subject, owner }: { subject: Subject; owner: boolean }) {
  const { t } = useTranslation("servers");
  const tabParam = useRouterState({ select: (state) => state.location.search.tab });
  const tab = serverTab(tabParam, owner);
  return (
    <>
      <Header subject={subject} owner={owner} />
      {owner && subject.server ? <ConnectionPanel server={subject.server} keys={subject.keys} /> : null}
      <ServerTabs serverId={subject.id} active={tab} owner={owner} />
      <div role="tabpanel" aria-label={t(`tabs.${tab}`)} className="flex flex-col gap-6">
        <TabContent tab={tab} subject={subject} owner={owner} />
      </div>
    </>
  );
}

export function ServerPage() {
  const { t } = useTranslation("servers");
  const { serverId } = useParams({ from: "/app/servers/$serverId" });
  const { subject, owner, error, pending } = useSubject(serverId);

  return (
    <div className="flex flex-col gap-6">
      <Link to="/servers" className="press inline-flex w-fit items-center gap-1.5 rounded-control text-muted hover:text-text">
        <ArrowLeftIcon size={16} aria-hidden />
        {t("back")}
      </Link>
      {pending ? <div aria-hidden className="skeleton h-24" /> : null}
      {error ? <InlineAlert tone="danger">{errorMessage(error, t)}</InlineAlert> : null}
      {!pending && !error && !subject ? <InlineAlert tone="danger">{t("errors.SERVER_NOT_FOUND", { ns: "common" })}</InlineAlert> : null}
      {subject && !pending ? <SubjectView subject={subject} owner={owner} /> : null}
    </div>
  );
}

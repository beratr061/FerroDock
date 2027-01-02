import { ArrowClockwiseIcon, ArrowCounterClockwiseIcon, PlayIcon, StopIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useParams, useRouterState } from "@tanstack/react-router";

import { BackupsPanel } from "@/shared/backups";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { PlacementPanel } from "@/shared/placement";
import { usePlaceCrumbs } from "@/shared/projects";
import { ServerLabel } from "@/shared/servers";
import { Breadcrumbs, Button, InlineAlert, StatusBadge } from "@/shared/ui";
import { LiveUsage } from "@/shared/usage";

import { ActivityPanel } from "./ActivityPanel";
import { databaseQuery, useDatabaseAction, type Database } from "./api";
import { ConnectionPanel } from "./ConnectionPanel";
import { DeleteDatabase } from "./DeleteDatabase";
import { ExternalPortPanel } from "./ExternalPortPanel";
import { LimitsPanel } from "./LimitsPanel";
import { databaseTab, DatabaseTabs, type DatabaseTab } from "./DatabaseTabs";
import { engineSummary, statusKey, statusTone } from "./presentation";

function Actions({ database }: { database: Database }) {
  const { t } = useTranslation("databases");
  const action = useDatabaseAction(database.id);
  const deploying = database.status === "deploying";
  const pending = (name: string): boolean => action.isPending && action.variables === name;

  return (
    <div className="flex flex-col gap-2 lg:items-end">
      <div className="flex flex-wrap gap-2">
        {database.running ? (
          <Button variant="secondary" busy={pending("restart")} disabled={deploying} icon={<ArrowCounterClockwiseIcon size={16} aria-hidden />} onClick={() => action.mutate("restart")}>
            {t("actions.restart")}
          </Button>
        ) : null}
        {database.running ? (
          <Button variant="secondary" busy={pending("stop")} disabled={deploying} icon={<StopIcon size={16} aria-hidden />} onClick={() => action.mutate("stop")}>
            {t("actions.stop")}
          </Button>
        ) : (
          <Button variant="secondary" busy={pending("start")} disabled={deploying} icon={<PlayIcon size={16} aria-hidden />} onClick={() => action.mutate("start")}>
            {t("actions.start")}
          </Button>
        )}
        <Button busy={pending("deploy") || deploying} icon={<ArrowClockwiseIcon size={16} aria-hidden />} onClick={() => action.mutate("deploy")}>
          {t("actions.redeploy")}
        </Button>
      </div>
      {action.isError ? <p className="text-[13px] text-danger">{errorMessage(action.error, t)}</p> : null}
    </div>
  );
}

function Header({ database }: { database: Database }) {
  const { t } = useTranslation("databases");
  const crumbs = usePlaceCrumbs(database.project_id, database.environment_id);
  return (
    <div className="flex flex-col gap-2">
      <Breadcrumbs crumbs={crumbs} />
      <header className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-3">
            <h1 className="text-xl text-text">{database.name}</h1>
            <StatusBadge tone={statusTone(database)} label={t(statusKey(database))} />
          </div>
          <p className="truncate font-mono text-[12px] text-subtle">{engineSummary(database)}</p>
          <ServerLabel serverId={database.server_id} />
        </div>
        <Actions database={database} />
      </header>
    </div>
  );
}

function Overview({ database }: { database: Database }) {
  return (
    <>
      <ConnectionPanel database={database} />
      <ExternalPortPanel key={database.external_port ?? "none"} database={database} />
      {database.status === "running" ? <LiveUsage owner={{ kind: "database", id: database.id }} /> : null}
    </>
  );
}

function TabContent({ tab, database }: { tab: DatabaseTab; database: Database }) {
  const { t } = useTranslation("databases");
  switch (tab) {
    case "overview":
      return <Overview database={database} />;
    case "logs":
      return <ActivityPanel database={database} />;
    case "backups":
      return <BackupsPanel target={{ kind: "database", id: database.id }} title={t("backups.title")} description={t("backups.description")} />;
    case "settings":
      return (
        <>
          <LimitsPanel key={`${database.memory_limit_mb ?? "-"}:${database.cpu_limit_millis ?? "-"}`} database={database} />
          <PlacementPanel kind="database" resource={database} />
          <DeleteDatabase database={database} />
        </>
      );
  }
}

export function DatabasePage() {
  const { t } = useTranslation("databases");
  const { databaseId } = useParams({ from: "/app/databases/$databaseId" });
  const tab = databaseTab(useRouterState({ select: (state) => state.location.search.tab }));
  const database = useQuery(databaseQuery(databaseId));
  const data = database.data;

  return (
    <div className="flex flex-col gap-6">
      {database.isPending ? <div aria-hidden className="skeleton h-24" /> : null}
      {database.isError ? <InlineAlert tone="danger">{errorMessage(database.error, t)}</InlineAlert> : null}
      {data ? (
        <>
          <Header database={data} />
          {data.status === "failed" ? (
            <InlineAlert tone="danger">
              {t("failed", { reason: t(`errors.${data.error_code ?? "UNKNOWN"}`, { defaultValue: data.error_code ?? "" }) })}
            </InlineAlert>
          ) : null}
          <DatabaseTabs active={tab} />
          <div role="tabpanel" aria-label={t(`tabs.${tab}`)} className="flex flex-col gap-8">
            <TabContent tab={tab} database={data} />
          </div>
        </>
      ) : null}
    </div>
  );
}

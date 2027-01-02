import { useQuery } from "@tanstack/react-query";
import { useParams, useRouterState } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { PlacementPanel } from "@/shared/placement";
import { TasksPanel } from "@/shared/tasks";
import { InlineAlert } from "@/shared/ui";
import { LiveUsage } from "@/shared/usage";

import { applicationQuery, type Application } from "./api";
import { ApplicationHeader } from "./ApplicationHeader";
import { ApplicationSettings, DeleteApplication } from "./ApplicationSettings";
import { ApplicationTabs } from "./ApplicationTabs";
import { ComposePreviewPanel } from "./build/ComposePreviewPanel";
import { ComposeTrustPanel } from "./ComposeTrustPanel";
import { DeliveryPanel } from "./delivery/DeliveryPanel";
import { DeploymentsPanel } from "./deployments/DeploymentsPanel";
import { DeployKeyPanel } from "./DeployKeyPanel";
import { DomainsPanel } from "./domains/DomainsPanel";
import { FilesPanel } from "./files/FilesPanel";
import { LogsPanel } from "./logs/LogsPanel";
import { PreviewsTab } from "./previews/PreviewsTab";
import { RequestsPanel } from "./requests/RequestsPanel";
import { RuntimePanel } from "./runtime/RuntimePanel";
import { VolumeBackups } from "./runtime/VolumeBackups";
import { defaultPort, isCompose, isConnected, usesHttpsGit } from "./sourceForm";
import { TagsPanel } from "./TagsPanel";
import { WorkloadPanel } from "./workload/WorkloadPanel";
import { GitCredentialPanel } from "./credentials/GitCredentialPanel";
import { applicationTab, tabsOf, type ApplicationTab } from "./tabs";
import { VariablesPanel } from "./variables/VariablesPanel";
import { RepositoryHookPanel } from "./webhooks/RepositoryHookPanel";
import { WebhookPanel } from "./webhooks/WebhookPanel";

function StorageTab({ application }: { application: Application }) {
  return (
    <>
      <RuntimePanel application={application} />
      {isCompose(application) ? null : (
        <>
          <FilesPanel applicationId={application.id} />
          <WorkloadPanel applicationId={application.id} />
        </>
      )}
      <VolumeBackups application={application} />
    </>
  );
}

function SettingsTab({ application }: { application: Application }) {
  const connected = isConnected(application);
  const stored = application.source.kind === "compose";
  return (
    <>
      <ApplicationSettings application={application} />
      <TagsPanel application={application} />
      <PlacementPanel kind="application" resource={application} />
      {stored ? null : <DeliveryPanel application={application} />}
      {connected ? <RepositoryHookPanel applicationId={application.id} /> : null}
      {connected || stored ? null : <WebhookPanel application={application} />}
      {isCompose(application) ? (
        <>
          <ComposeTrustPanel application={application} />
          <ComposePreviewPanel applicationId={application.id} />
        </>
      ) : null}
      {connected ? null : <DeployKeyPanel application={application} />}
      {usesHttpsGit(application) && !connected ? <GitCredentialPanel applicationId={application.id} /> : null}
      <DeleteApplication application={application} />
    </>
  );
}

function TabContent({ tab, application }: { tab: ApplicationTab; application: Application }) {
  switch (tab) {
    case "deployments":
      return <DeploymentsPanel application={application} />;
    case "logs":
      return <LogsPanel applicationId={application.id} />;
    case "monitoring":
      return (
        <>
          <LiveUsage owner={{ kind: "application", id: application.id }} />
          <RequestsPanel applicationId={application.id} />
        </>
      );
    case "environment":
      return (
        <>
          <VariablesPanel application={application} />
          {isConnected(application) ? <VariablesPanel application={application} preview /> : null}
        </>
      );
    case "domains":
      return (
        <DomainsPanel
          applicationId={application.id}
          compose={isCompose(application)}
          defaultPort={defaultPort(application)}
        />
      );
    case "previews":
      return <PreviewsTab application={application} />;
    case "storage":
      return <StorageTab application={application} />;
    case "tasks":
      return <TasksPanel owner={{ kind: "application", id: application.id, compose: isCompose(application) }} />;
    case "settings":
      return <SettingsTab application={application} />;
  }
}

export function ApplicationPage() {
  const { t } = useTranslation("applications");
  const { applicationId } = useParams({ from: "/app/applications/$applicationId" });
  const tabParam = useRouterState({ select: (state) => state.location.search.tab });
  const application = useQuery(applicationQuery(applicationId));
  const data = application.data;
  const tabs = data ? tabsOf(data) : [];
  const tab = applicationTab(tabParam, tabs);

  return (
    <div className="flex flex-col gap-6">
      {application.isPending ? <div aria-hidden className="skeleton h-24" /> : null}
      {application.isError ? <InlineAlert tone="danger">{errorMessage(application.error, t)}</InlineAlert> : null}
      {data ? (
        <>
          <ApplicationHeader application={data} />
          <ApplicationTabs tabs={tabs} active={tab} />
          <div role="tabpanel" aria-label={t(`tabs.${tab}`)} className="flex flex-col gap-8">
            <TabContent tab={tab} application={data} />
          </div>
        </>
      ) : null}
    </div>
  );
}

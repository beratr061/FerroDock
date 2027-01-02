import { ArrowCounterClockwiseIcon, ArrowSquareOutIcon, PlayIcon, StopIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { usePlaceCrumbs } from "@/shared/projects";
import { ServerLabel } from "@/shared/servers";
import { servicesQuery, ServiceStateBadge } from "@/shared/services";
import { Breadcrumbs, Button, type Crumb } from "@/shared/ui";

import { containersQuery, useApplicationAction, type Application } from "./api";
import { ContainerTerminal } from "./ContainerTerminal";
import { useDeploy } from "./deployments/api";
import { DeployButtons } from "./deployments/DeployButtons";
import { sourceSummary } from "./sourceForm";

function useCrumbs(application: Application): Crumb[] {
  const { t } = useTranslation("applications");
  const place = usePlaceCrumbs(application.project_id, application.environment_id);
  return application.preview_of
    ? [...place, { label: t("tabs.previews"), to: `/applications/${application.preview_of}`, search: { tab: "previews" } }]
    : place;
}

function LifecycleButtons({ application, deploying }: { application: Application; deploying: boolean }) {
  const { t } = useTranslation("applications");
  const containers = useQuery(containersQuery(application.id));
  const action = useApplicationAction(application.id);
  const pending = (name: string): boolean => action.isPending && action.variables === name;
  if (!containers.data || containers.data.length === 0) {
    return null;
  }
  const disabled = deploying || action.isPending;
  return containers.data.some((container) => container.running) ? (
    <>
      <Button variant="secondary" busy={pending("restart")} disabled={disabled} icon={<ArrowCounterClockwiseIcon size={16} aria-hidden />} onClick={() => action.mutate("restart")}>
        {t("lifecycle.restart")}
      </Button>
      <Button variant="secondary" busy={pending("stop")} disabled={disabled} icon={<StopIcon size={16} aria-hidden />} onClick={() => action.mutate("stop")}>
        {t("lifecycle.stop")}
      </Button>
    </>
  ) : (
    <Button variant="secondary" busy={pending("start")} disabled={disabled} icon={<PlayIcon size={16} aria-hidden />} onClick={() => action.mutate("start")}>
      {t("lifecycle.start")}
    </Button>
  );
}

function Actions({ application, deploying }: { application: Application; deploying: boolean }) {
  const { t } = useTranslation("applications");
  const navigate = useNavigate();
  const deploy = useDeploy(application.id);
  const onDeploy = (rebuild: boolean): void =>
    deploy.mutate(rebuild, {
      onSuccess: (created) =>
        void navigate({
          to: "/applications/$applicationId",
          params: { applicationId: application.id },
          search: { tab: "deployments", deployment: created.id },
          replace: true,
        }),
    });
  return (
    <div className="flex flex-col gap-2 lg:items-end">
      <div className="flex flex-wrap gap-2">
        <ContainerTerminal application={application} />
        <LifecycleButtons application={application} deploying={deploying} />
        <DeployButtons application={application} pending={deploy.isPending} onDeploy={onDeploy} />
      </div>
      {deploy.isError ? <p role="alert" className="text-[13px] text-danger">{errorMessage(deploy.error, t)}</p> : null}
    </div>
  );
}

export function ApplicationHeader({ application }: { application: Application }) {
  const crumbs = useCrumbs(application);
  const services = useQuery(servicesQuery);
  const service = services.data?.find(({ id }) => id === application.id);
  return (
    <div className="flex flex-col gap-2">
      <Breadcrumbs crumbs={crumbs} />
      <header className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
        <div className="flex min-w-0 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-3">
            <h1 className="text-xl text-text">{application.name}</h1>
            {service ? <ServiceStateBadge state={service.state} /> : null}
          </div>
          {service?.address ? (
            <a
              href={service.address}
              target="_blank"
              rel="noreferrer"
              className="inline-flex w-fit max-w-full items-center gap-1.5 text-text underline decoration-border-strong underline-offset-4 hover:decoration-text"
            >
              <span className="truncate">{service.address}</span>
              <ArrowSquareOutIcon size={14} aria-hidden className="shrink-0 text-muted" />
            </a>
          ) : null}
          <p className="truncate font-mono text-[12px] text-subtle">{sourceSummary(application)}</p>
          <ServerLabel serverId={application.server_id} />
          {application.description ? <p className="max-w-2xl text-muted">{application.description}</p> : null}
        </div>
        <Actions application={application} deploying={service?.state === "deploying"} />
      </header>
    </div>
  );
}

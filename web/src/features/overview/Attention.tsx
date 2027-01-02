import { CheckCircleIcon, HardDrivesIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import type { Project } from "@/shared/projects";
import { serversQuery, type Server } from "@/shared/servers";
import { needsAttention, ServiceRow, type Service } from "@/shared/services";
import { StatusBadge } from "@/shared/ui";

function placeOf(service: Service, projects: Project[]): string | undefined {
  const project = projects.find(({ id }) => id === service.project_id);
  const environment = project?.environments.find(({ id }) => id === service.environment_id);
  return project && environment ? `${project.name} / ${environment.name}` : undefined;
}

function ServerLink({ server }: { server: Server }) {
  const { t } = useTranslation("servers");
  return (
    <li className="border-b border-border last:border-b-0">
      <Link
        to="/servers/$serverId"
        params={{ serverId: server.id }}
        className="flex items-center gap-3 px-4 py-3 hover:bg-surface-hover"
      >
        <HardDrivesIcon size={18} aria-hidden className="shrink-0 text-muted" />
        <span className="min-w-0 flex-1 truncate font-medium text-text">{server.name}</span>
        <StatusBadge tone="danger" label={t("status.failed")} />
      </Link>
    </li>
  );
}

export function Attention({ services, projects }: { services: Service[]; projects: Project[] }) {
  const { t } = useTranslation("overview");
  const servers = useQuery(serversQuery);
  const troubled = services.filter(needsAttention);
  const down = servers.data?.filter((server) => server.status === "failed") ?? [];

  if (troubled.length + down.length === 0) {
    return (
      <p className="flex items-center gap-2.5 rounded-panel border border-border bg-surface px-4 py-3.5 text-muted">
        <CheckCircleIcon size={18} aria-hidden className="text-success" />
        {t("attention.none")}
      </p>
    );
  }
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("attention.title")}</h2>
      <ul className="overflow-hidden rounded-panel border border-border bg-surface">
        {down.map((server) => (
          <ServerLink key={server.id} server={server} />
        ))}
        {troubled.map((service) => (
          <ServiceRow key={service.id} service={service} place={placeOf(service, projects)} />
        ))}
      </ul>
    </section>
  );
}

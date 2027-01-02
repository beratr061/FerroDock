import { CaretRightIcon } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { countStates, type Service } from "@/shared/services";
import { StatusBadge, type StatusTone } from "@/shared/ui";

import type { Project } from "./api";

interface Health {
  tone: StatusTone;
  key: string;
  count: number;
}

function healthOf(services: Service[]): Health | null {
  const { running, deploying, attention } = countStates(services);
  if (services.length === 0) {
    return null;
  }
  if (attention > 0) {
    return { tone: "danger", key: "health.attention", count: attention };
  }
  if (deploying > 0) {
    return { tone: "info", key: "health.deploying", count: deploying };
  }
  return { tone: running > 0 ? "success" : "neutral", key: "health.running", count: running };
}

interface ProjectRowProps {
  project: Project;
  services: Service[] | undefined;
}

export function ProjectRow({ project, services }: ProjectRowProps) {
  const { t } = useTranslation("projects");
  const health = services ? healthOf(services) : null;
  return (
    <li className="border-b border-border last:border-b-0">
      <Link
        to="/projects/$projectId"
        params={{ projectId: project.id }}
        className="group grid grid-cols-[minmax(0,1fr)_auto_16px] items-center gap-x-4 px-4 py-3.5 hover:bg-surface-hover md:grid-cols-[minmax(0,5fr)_minmax(0,4fr)_5rem_10rem_16px]"
      >
        <div className="min-w-0">
          <p className="truncate font-medium text-text">{project.name}</p>
          <p className="truncate text-[13px] text-subtle">{project.description || t("noDescription")}</p>
        </div>
        <p className="hidden truncate font-mono text-[12px] text-subtle md:block">
          <span className="sr-only">{t("environments.title")}: </span>
          {project.environments.map(({ slug }) => slug).join(", ")}
        </p>
        <p className="hidden text-[13px] text-muted tabular-nums md:block">
          {services ? t("serviceCount", { total: services.length }) : ""}
        </p>
        <span>{health ? <StatusBadge tone={health.tone} label={t(health.key, { count: health.count })} /> : null}</span>
        <CaretRightIcon size={16} aria-hidden className="text-subtle group-hover:text-text" />
      </Link>
    </li>
  );
}

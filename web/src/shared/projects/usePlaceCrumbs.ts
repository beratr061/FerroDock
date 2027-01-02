import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import type { Crumb } from "@/shared/ui";

import { projectsQuery } from "./api";

export function usePlaceCrumbs(projectId: string, environmentId?: string): Crumb[] {
  const { t } = useTranslation("projects");
  const projects = useQuery(projectsQuery);
  const project = projects.data?.find(({ id }) => id === projectId);
  const environment = project?.environments.find(({ id }) => id === environmentId);
  const crumbs: Crumb[] = [{ label: t("title"), to: "/projects" }];
  if (project) {
    crumbs.push({ label: project.name, to: `/projects/${project.id}` });
  }
  if (project && environment) {
    crumbs.push({ label: environment.name, to: `/projects/${project.id}`, search: { environment: environment.id } });
  }
  return crumbs;
}

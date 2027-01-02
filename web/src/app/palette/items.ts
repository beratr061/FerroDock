import { useQuery } from "@tanstack/react-query";

import { projectsQuery, type Project } from "@/shared/projects";
import { servicesQuery, type Service } from "@/shared/services";
import { useMembership } from "@/shared/session";

import type { PaletteItem } from "./matching";

const PAGES: { key: string; to: string; panel?: true }[] = [
  { key: "nav.overview", to: "/" },
  { key: "nav.projects", to: "/projects" },
  { key: "nav.servers", to: "/servers" },
  { key: "palette.pages.appearance", to: "/settings/appearance" },
  { key: "palette.pages.security", to: "/settings/security" },
  { key: "palette.pages.team", to: "/settings/team" },
  { key: "palette.pages.git", to: "/settings/git" },
  { key: "palette.pages.account", to: "/settings/account" },
  { key: "palette.pages.registries", to: "/settings/registries" },
  { key: "palette.pages.variables", to: "/settings/variables" },
  { key: "palette.pages.notifications", to: "/settings/notifications" },
  { key: "palette.pages.storage", to: "/settings/storage" },
  { key: "palette.pages.apiKeys", to: "/settings/api-keys" },
  { key: "palette.pages.audit", to: "/settings/audit" },
  { key: "palette.pages.backups", to: "/settings/backups", panel: true },
  { key: "palette.pages.cleanup", to: "/settings/cleanup", panel: true },
  { key: "palette.pages.updates", to: "/settings/updates", panel: true },
];

function projectItem(project: Project): PaletteItem {
  return { id: project.id, kind: "project", label: project.name, detail: project.slug, to: `/projects/${project.id}` };
}

function serviceItem(service: Service, projects: Project[]): PaletteItem {
  const project = projects.find(({ id }) => id === service.project_id);
  const environment = project?.environments.find(({ id }) => id === service.environment_id);
  return {
    id: service.id,
    kind: service.kind,
    label: service.name,
    detail: [project?.name, environment?.name].filter(Boolean).join(" / "),
    to: service.kind === "database" ? `/databases/${service.id}` : `/applications/${service.id}`,
  };
}

export function usePaletteItems(t: (key: string) => string): PaletteItem[] {
  const projects = useQuery(projectsQuery).data ?? [];
  const services = useQuery(servicesQuery).data ?? [];
  const ownsPanel = useMembership()?.owns_panel !== false;
  const pages = PAGES.filter((page) => ownsPanel || !page.panel).map(
    (page): PaletteItem => ({ id: page.to, kind: "page", label: t(page.key), detail: page.to, to: page.to }),
  );
  return [...pages, ...projects.map(projectItem), ...services.map((service) => serviceItem(service, projects))];
}

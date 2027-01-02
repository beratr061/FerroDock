import { useState } from "react";
import { CubeIcon, PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useRouterState } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { servicesQuery } from "@/shared/services";
import { Button, EmptyState, InlineAlert, TextField } from "@/shared/ui";

import { projectsQuery, type Project } from "./api";
import { CreateProjectForm } from "./CreateProjectForm";
import { ProjectRow } from "./ProjectRow";
import { TagsSection } from "./TagsSection";

const SEARCH_FROM = 6;

function ListSkeleton() {
  return (
    <div aria-hidden className="flex flex-col gap-2">
      <div className="skeleton h-16" />
      <div className="skeleton h-16" />
    </div>
  );
}

function ProjectList({ projects }: { projects: Project[] }) {
  const { t } = useTranslation("projects");
  const services = useQuery(servicesQuery);
  const [search, setSearch] = useState("");
  const wanted = search.trim().toLocaleLowerCase();
  const visible = projects.filter(({ name }) => name.toLocaleLowerCase().includes(wanted));
  return (
    <div className="flex flex-col gap-3">
      {projects.length > SEARCH_FROM ? (
        <TextField
          type="search"
          label={t("search")}
          className="max-w-sm"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      ) : null}
      {visible.length > 0 ? (
        <ul className="overflow-hidden rounded-panel border border-border bg-surface">
          {visible.map((project) => (
            <ProjectRow
              key={project.id}
              project={project}
              services={services.data?.filter(({ project_id }) => project_id === project.id)}
            />
          ))}
        </ul>
      ) : null}
    </div>
  );
}

export function ProjectsPage() {
  const { t } = useTranslation("projects");
  const projects = useQuery(projectsQuery);
  const navigate = useNavigate();
  const asked = useRouterState({ select: (state) => state.location.search.create === true });
  const [creating, setCreating] = useState(asked);

  const onCreated = (project: Project): void => {
    void navigate({ to: "/projects/$projectId", params: { projectId: project.id } });
  };

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl text-text">{t("title")}</h1>
          <p className="text-muted">{t("subtitle")}</p>
        </div>
        {creating ? null : (
          <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setCreating(true)}>
            {t("create")}
          </Button>
        )}
      </header>
      {creating ? <CreateProjectForm onCreated={onCreated} onCancel={() => setCreating(false)} /> : null}
      {projects.isPending ? <ListSkeleton /> : null}
      {projects.isError ? <InlineAlert tone="danger">{errorMessage(projects.error, t)}</InlineAlert> : null}
      {projects.data?.length === 0 && !creating ? (
        <EmptyState
          icon={<CubeIcon size={22} aria-hidden />}
          title={t("empty.title")}
          description={t("empty.description")}
        />
      ) : null}
      {projects.data ? <ProjectList projects={projects.data} /> : null}
      <TagsSection />
    </div>
  );
}

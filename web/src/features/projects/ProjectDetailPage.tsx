import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useParams, useRouterState } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Breadcrumbs, InlineAlert } from "@/shared/ui";

import { projectQuery, type Project } from "./api";
import { EnvironmentList } from "./EnvironmentList";
import { DeleteProject, ProjectSettings } from "./ProjectSettings";
import { projectTab, ProjectTabs, type ProjectTab } from "./ProjectTabs";
import { ProjectVariables } from "./ProjectVariables";

type RenderServices = (project: Project) => ReactNode;

interface TabContentProps {
  tab: ProjectTab;
  project: Project;
  renderServices: RenderServices;
}

function TabContent({ tab, project, renderServices }: TabContentProps) {
  switch (tab) {
    case "services":
      return renderServices(project);
    case "environments":
      return <EnvironmentList project={project} />;
    case "variables":
      return <ProjectVariables project={project} />;
    case "settings":
      return (
        <>
          <ProjectSettings project={project} />
          <DeleteProject project={project} />
        </>
      );
  }
}

export function ProjectDetailPage({ renderServices }: { renderServices: RenderServices }) {
  const { t } = useTranslation("projects");
  const { projectId } = useParams({ from: "/app/projects/$projectId" });
  const tab = projectTab(useRouterState({ select: (state) => state.location.search.tab }));
  const project = useQuery(projectQuery(projectId));

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <Breadcrumbs crumbs={[{ label: t("title"), to: "/projects" }]} />
        {project.data ? (
          <header className="flex flex-col gap-1">
            <h1 className="text-xl text-text">{project.data.name}</h1>
            {project.data.description ? <p className="max-w-2xl text-muted">{project.data.description}</p> : null}
          </header>
        ) : null}
      </div>
      {project.isPending ? <div aria-hidden className="skeleton h-24" /> : null}
      {project.isError ? <InlineAlert tone="danger">{errorMessage(project.error, t)}</InlineAlert> : null}
      {project.data ? (
        <>
          <ProjectTabs active={tab} />
          <div role="tabpanel" aria-label={t(`tabs.${tab}`)} className="flex flex-col gap-8">
            <TabContent tab={tab} project={project.data} renderServices={renderServices} />
          </div>
        </>
      ) : null}
    </div>
  );
}

import { useQuery } from "@tanstack/react-query";
import { useNavigate, useParams, useRouterState } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { usePlaceCrumbs } from "@/shared/projects";
import { Breadcrumbs, InlineAlert, SegmentedControl, type Crumb } from "@/shared/ui";

import { projectQuery } from "./api";
import { InstallForm } from "./InstallForm";
import { TemplateGallery } from "./TemplateGallery";

function useCrumbs(projectId: string, environmentId: string | undefined, installing: boolean): Crumb[] {
  const { t } = useTranslation("applications");
  const place = usePlaceCrumbs(projectId, environmentId);
  return installing && environmentId
    ? [...place, { label: t("templates.title"), to: `/projects/${projectId}/templates`, search: { environment: environmentId } }]
    : place;
}

interface ContentProps {
  projectId: string;
  environmentId: string;
  template: string | undefined;
}

function Content({ projectId, environmentId, template }: ContentProps) {
  return template ? (
    <InstallForm templateId={template} environmentId={environmentId} />
  ) : (
    <TemplateGallery projectId={projectId} environmentId={environmentId} />
  );
}

export function TemplatesPage() {
  const { t } = useTranslation("applications");
  const { projectId } = useParams({ from: "/app/projects/$projectId/templates" });
  const search = useRouterState({ select: (state) => state.location.search });
  const navigate = useNavigate();
  const project = useQuery(projectQuery(projectId));
  const environments = project.data?.environments ?? [];
  const environment = environments.find(({ id }) => id === search.environment) ?? environments[0];
  const template = search.template;
  const crumbs = useCrumbs(projectId, environment?.id, Boolean(template));
  const choose = (id: string): void =>
    void navigate({
      to: "/projects/$projectId/templates",
      params: { projectId },
      search: template ? { environment: id, template } : { environment: id },
    });

  return (
    <div className="flex flex-col gap-6">
      <Breadcrumbs crumbs={crumbs} />
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl text-text">{t("templates.title")}</h1>
          <p className="max-w-2xl text-muted">{t("templates.description")}</p>
        </div>
        {environment && environments.length > 1 ? (
          <SegmentedControl
            label={t("templates.environment")}
            value={environment.id}
            segments={environments.map(({ id, name }) => ({ value: id, label: name }))}
            onChange={choose}
          />
        ) : null}
      </header>
      {project.isError ? <InlineAlert tone="danger">{errorMessage(project.error, t)}</InlineAlert> : null}
      {environment ? <Content projectId={projectId} environmentId={environment.id} template={template} /> : null}
    </div>
  );
}

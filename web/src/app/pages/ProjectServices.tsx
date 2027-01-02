import { useState } from "react";
import { DatabaseIcon, PlusIcon, SquaresFourIcon, StackIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";

import { CreateApplicationForm } from "@/features/applications";
import { CreateDatabaseForm } from "@/features/databases";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { pickEnvironment, type Project } from "@/shared/projects";
import { matchesService, ServiceRow, servicesQuery, type Service } from "@/shared/services";
import { Button, EmptyState, InlineAlert, SegmentedControl, TextField } from "@/shared/ui";

type Creating = "application" | "database" | null;

const SEARCH_FROM = 6;

interface ActionsProps {
  projectId: string;
  environmentId: string;
  onCreate: (kind: Creating) => void;
}

function CreateActions({ projectId, environmentId, onCreate }: ActionsProps) {
  const { t } = useTranslation("applications");
  return (
    <div className="flex flex-wrap gap-2">
      <Link
        to="/projects/$projectId/templates"
        params={{ projectId }}
        search={{ environment: environmentId }}
        className="press inline-flex h-9 items-center gap-2 rounded-control border border-border bg-surface px-3.5 font-medium text-text hover:bg-surface-raised"
      >
        <SquaresFourIcon size={16} aria-hidden />
        {t("fromTemplate")}
      </Link>
      <Button variant="secondary" icon={<DatabaseIcon size={16} aria-hidden />} onClick={() => onCreate("database")}>
        {t("new", { ns: "databases" })}
      </Button>
      <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => onCreate("application")}>
        {t("new")}
      </Button>
    </div>
  );
}

function ServiceList({ services }: { services: Service[] }) {
  const { t } = useTranslation("projects");
  const [search, setSearch] = useState("");
  const visible = services.filter((service) => matchesService(service, search));
  return (
    <div className="flex flex-col gap-3">
      {services.length > SEARCH_FROM ? (
        <TextField
          type="search"
          label={t("services.search")}
          className="max-w-sm"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      ) : null}
      {visible.length > 0 ? (
        <ul className="overflow-hidden rounded-panel border border-border bg-surface">
          {visible.map((service) => (
            <ServiceRow key={service.id} service={service} />
          ))}
        </ul>
      ) : (
        <p className="rounded-panel border border-border bg-surface px-4 py-6 text-muted">{t("services.noMatch")}</p>
      )}
    </div>
  );
}

function EnvironmentServices({ environmentId, creating }: { environmentId: string; creating: boolean }) {
  const { t } = useTranslation("projects");
  const services = useQuery(servicesQuery);
  const own = services.data?.filter((service) => service.environment_id === environmentId);
  if (services.isError) {
    return <InlineAlert tone="danger">{errorMessage(services.error, t)}</InlineAlert>;
  }
  if (!own) {
    return <div aria-hidden className="skeleton h-40" />;
  }
  if (own.length > 0) {
    return <ServiceList services={own} />;
  }
  return creating ? null : (
    <EmptyState icon={<StackIcon size={22} aria-hidden />} title={t("services.emptyTitle")} description={t("services.emptyDescription")} />
  );
}

export function ProjectServices({ project }: { project: Project }) {
  const { t } = useTranslation("projects");
  const navigate = useNavigate();
  const wanted = useRouterState({ select: (state) => state.location.search.environment });
  const [creating, setCreating] = useState<Creating>(null);
  const environmentId = pickEnvironment(project.environments, wanted)?.id ?? "";
  const close = (): void => setCreating(null);
  const choose = (environment: string): void =>
    void navigate({ to: "/projects/$projectId", params: { projectId: project.id }, search: { environment }, replace: true });

  return (
    <section className="flex flex-col gap-4">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <SegmentedControl
          label={t("placement.environment")}
          value={environmentId}
          segments={project.environments.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={choose}
        />
        {creating ? null : <CreateActions projectId={project.id} environmentId={environmentId} onCreate={setCreating} />}
      </header>
      {creating ? (
        <div className="rounded-panel border border-border bg-surface">
          {creating === "application" ? (
            <CreateApplicationForm key={environmentId} environmentId={environmentId} onCancel={close} />
          ) : (
            <CreateDatabaseForm key={environmentId} environmentId={environmentId} onCancel={close} />
          )}
        </div>
      ) : null}
      <EnvironmentServices key={environmentId} environmentId={environmentId} creating={creating !== null} />
    </section>
  );
}

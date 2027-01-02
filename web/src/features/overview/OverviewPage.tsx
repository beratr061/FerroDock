import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { projectsQuery } from "@/shared/projects";
import { countStates, servicesQuery } from "@/shared/services";
import { InlineAlert } from "@/shared/ui";

import { Attention } from "./Attention";
import { FirstSteps } from "./FirstSteps";
import { RecentDeployments } from "./RecentDeployments";
import { StateSummary } from "./StateSummary";

export function OverviewPage() {
  const { t } = useTranslation("overview");
  const projects = useQuery(projectsQuery);
  const services = useQuery(servicesQuery);
  const error = projects.error ?? services.error;
  const fresh = projects.data?.length === 0;

  return (
    <div className="flex flex-col gap-8">
      <header className="flex flex-col gap-1">
        <h1 className="text-xl text-text">{t("title")}</h1>
        <p className="text-muted">{t("subtitle")}</p>
      </header>
      {error ? <InlineAlert tone="danger">{errorMessage(error, t)}</InlineAlert> : null}
      {fresh ? <FirstSteps /> : null}
      {!fresh && !error && !services.data ? <div aria-hidden className="skeleton h-24" /> : null}
      {!fresh && services.data ? (
        <>
          <StateSummary counts={countStates(services.data)} />
          <Attention services={services.data} projects={projects.data ?? []} />
        </>
      ) : null}
      {fresh ? null : <RecentDeployments />}
    </div>
  );
}

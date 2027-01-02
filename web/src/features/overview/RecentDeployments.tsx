import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { relativeTime } from "@/shared/lib/relativeTime";
import { deploymentRevision, RUN_TONES } from "@/shared/output/status";
import { InlineAlert, StatusBadge } from "@/shared/ui";

import { recentDeploymentsQuery, type RecentDeployment } from "./api";

function DeploymentLink({ recent }: { recent: RecentDeployment }) {
  const { t, i18n } = useTranslation("applications");
  const { deployment } = recent;
  return (
    <li className="border-b border-border last:border-b-0">
      <Link
        to="/applications/$applicationId"
        params={{ applicationId: deployment.application_id }}
        search={{ tab: "deployments", deployment: deployment.id }}
        className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-1 px-4 py-3 hover:bg-surface-hover md:grid-cols-[minmax(0,5fr)_minmax(0,4fr)_7rem_8rem]"
      >
        <span className="min-w-0">
          <span className="block truncate font-medium text-text">{recent.application_name}</span>
          <span className="block truncate text-[12px] text-subtle">
            {recent.project_name} / {recent.environment_name}
          </span>
        </span>
        <span className="hidden min-w-0 md:block">
          <span className="block truncate text-[13px] text-muted">{t(`deployments.kind.${deployment.kind}`)}</span>
          <span className="block truncate font-mono text-[12px] text-subtle">{deploymentRevision(deployment)}</span>
        </span>
        <span className="justify-self-end md:justify-self-start">
          <StatusBadge tone={RUN_TONES[deployment.status]} label={t(`deployments.status.${deployment.status}`)} />
        </span>
        <time dateTime={deployment.created_at} className="hidden text-right text-[13px] text-subtle md:block">
          {relativeTime(deployment.created_at, i18n.language)}
        </time>
      </Link>
    </li>
  );
}

export function RecentDeployments() {
  const { t } = useTranslation("overview");
  const recent = useQuery(recentDeploymentsQuery);
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("recent.title")}</h2>
      {recent.isPending ? <div aria-hidden className="skeleton h-40" /> : null}
      {recent.isError ? <InlineAlert tone="danger">{errorMessage(recent.error, t)}</InlineAlert> : null}
      {recent.data?.length === 0 ? (
        <p className="rounded-panel border border-border bg-surface px-4 py-6 text-muted">{t("recent.empty")}</p>
      ) : null}
      {recent.data && recent.data.length > 0 ? (
        <ul className="overflow-hidden rounded-panel border border-border bg-surface">
          {recent.data.map((entry) => (
            <DeploymentLink key={entry.deployment.id} recent={entry} />
          ))}
        </ul>
      ) : null}
    </section>
  );
}

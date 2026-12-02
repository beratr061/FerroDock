import { useState } from "react";
import { GlobeIcon, PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { AddDomainForm } from "./DomainEditors";
import { DomainRow } from "./DomainRow";
import { domainsQuery, type Domain } from "./api";

interface DomainListProps {
  applicationId: string;
  compose: boolean;
  domains: Domain[] | undefined;
  adding: boolean;
}

function DomainList({ applicationId, compose, domains, adding }: DomainListProps) {
  const { t } = useTranslation("applications");
  if (domains?.length === 0 && !adding) {
    return <p className="px-4 py-6 text-muted">{t("domains.empty")}</p>;
  }
  return (
    <ul>
      {(domains ?? []).map((domain) => (
        <DomainRow key={domain.id} applicationId={applicationId} compose={compose} domain={domain} />
      ))}
    </ul>
  );
}

interface DomainsPanelProps {
  applicationId: string;
  compose: boolean;
  defaultPort: string;
}

export function DomainsPanel({ applicationId, compose, defaultPort }: DomainsPanelProps) {
  const { t } = useTranslation("applications");
  const domains = useQuery(domainsQuery(applicationId));
  const [adding, setAdding] = useState(false);

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h2 className="flex items-center gap-2 text-lg text-text">
            <GlobeIcon size={18} aria-hidden />
            {t("domains.title")}
          </h2>
          <p className="max-w-2xl text-muted">{t("domains.description")}</p>
        </div>
        {adding ? null : (
          <Button variant="secondary" icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setAdding(true)}>
            {t("domains.new")}
          </Button>
        )}
      </header>
      {domains.data?.proxy_enabled === false ? <InlineAlert tone="warning">{t("domains.proxyDisabled")}</InlineAlert> : null}
      {domains.isError ? <InlineAlert tone="danger">{errorMessage(domains.error, t)}</InlineAlert> : null}
      <div className="overflow-hidden rounded-panel border border-border bg-surface">
        {adding ? (
          <AddDomainForm
            applicationId={applicationId}
            compose={compose}
            defaultPort={defaultPort}
            suggestedHost={domains.data?.suggested_host ?? null}
            onDone={() => setAdding(false)}
          />
        ) : null}
        <DomainList applicationId={applicationId} compose={compose} domains={domains.data?.domains} adding={adding} />
      </div>
    </section>
  );
}

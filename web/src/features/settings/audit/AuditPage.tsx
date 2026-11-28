import { useState } from "react";
import { useInfiniteQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, SelectField } from "@/shared/ui";

import { auditQuery, RESOURCE_TYPES } from "./api";
import { AuditRow } from "./AuditRow";

export function AuditPage() {
  const { t } = useTranslation("settings");
  const [resourceType, setResourceType] = useState("");
  const audit = useInfiniteQuery(auditQuery(resourceType));
  const entries = audit.data?.pages.flatMap((page) => page.entries) ?? [];
  const options = [
    { value: "", label: t("audit.allResources") },
    ...RESOURCE_TYPES.map((type) => ({ value: type, label: t(`audit.resources.${type}`) })),
  ];

  return (
    <section className="flex flex-col gap-4">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div className="flex max-w-2xl flex-col gap-1">
          <h2 className="text-lg text-text">{t("audit.title")}</h2>
          <p className="text-muted">{t("audit.description")}</p>
        </div>
        <SelectField
          label={t("audit.filter")}
          options={options}
          value={resourceType}
          onChange={(event) => setResourceType(event.target.value)}
          className="w-56"
        />
      </header>
      {audit.isError ? <InlineAlert tone="danger">{errorMessage(audit.error, t)}</InlineAlert> : null}
      <div className="overflow-hidden rounded-panel border border-border bg-surface">
        {audit.data && entries.length === 0 ? <p className="px-4 py-6 text-muted">{t("audit.empty")}</p> : null}
        <ol>
          {entries.map((entry) => (
            <AuditRow key={entry.id} entry={entry} />
          ))}
        </ol>
      </div>
      {audit.hasNextPage ? (
        <div className="flex justify-center">
          <Button variant="secondary" busy={audit.isFetchingNextPage} onClick={() => void audit.fetchNextPage()}>
            {t("audit.more")}
          </Button>
        </div>
      ) : null}
    </section>
  );
}

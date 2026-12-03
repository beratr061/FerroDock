import { useState } from "react";
import { RocketLaunchIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button } from "@/shared/ui";

import { tagsQuery, useDeployTag, type Tag } from "./api";

function TagRow({ tag }: { tag: Tag }) {
  const { t } = useTranslation("projects");
  const deploy = useDeployTag();
  const [confirming, setConfirming] = useState(false);
  const onDeploy = (): void => deploy.mutate(tag.name, { onSettled: () => setConfirming(false) });

  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <p className="truncate font-mono text-[13px] text-text">{tag.name}</p>
        <p className="text-[13px] text-subtle">{t("tags.applications", { total: tag.applications.length })}</p>
        {deploy.data ? (
          <p role="status" className="text-[13px] text-muted">
            {t("tags.started", { started: deploy.data.started, refused: deploy.data.refused })}
          </p>
        ) : null}
        {deploy.isError ? <p className="text-[13px] text-danger">{errorMessage(deploy.error, t)}</p> : null}
      </div>
      {confirming ? (
        <div className="flex gap-2">
          <Button variant="ghost" onClick={() => setConfirming(false)}>
            {t("actions.cancel", { ns: "common" })}
          </Button>
          <Button busy={deploy.isPending} onClick={onDeploy}>
            {t("tags.confirm")}
          </Button>
        </div>
      ) : (
        <Button variant="secondary" icon={<RocketLaunchIcon size={16} aria-hidden />} onClick={() => setConfirming(true)}>
          {t("tags.deploy")}
        </Button>
      )}
    </li>
  );
}

export function TagsSection() {
  const { t } = useTranslation("projects");
  const tags = useQuery(tagsQuery);
  if (!tags.data || tags.data.length === 0) {
    return null;
  }
  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("tags.title")}</h2>
        <p className="text-muted">{t("tags.description")}</p>
      </header>
      <ul className="overflow-hidden rounded-panel border border-border bg-surface">
        {tags.data.map((tag) => (
          <TagRow key={tag.name} tag={tag} />
        ))}
      </ul>
    </section>
  );
}

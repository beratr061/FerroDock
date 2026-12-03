import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { RUN_TONES } from "@/shared/output/status";
import { Button, InlineAlert, StatusBadge } from "@/shared/ui";

import { previewsQuery, useRemovePreview, type Preview } from "./api";

const LINK = "rounded-control text-muted underline underline-offset-2 hover:text-text";

function PreviewStatus({ preview }: { preview: Preview }) {
  const { t } = useTranslation("applications");
  if (preview.removing) {
    return <StatusBadge tone="neutral" label={t("previews.removing")} />;
  }
  const status = preview.status ?? "queued";
  return (
    <StatusBadge
      tone={RUN_TONES[status]}
      label={status === "succeeded" ? t("deployments.status.live") : t(`deployments.status.${status}`)}
    />
  );
}

function RemoveButton({ parentId, preview }: { parentId: string; preview: Preview }) {
  const { t } = useTranslation("applications");
  const remove = useRemovePreview(parentId);
  const [confirming, setConfirming] = useState(false);
  return (
    <div className="flex flex-wrap items-center gap-2">
      {remove.isError ? <p className="text-[13px] text-danger">{errorMessage(remove.error, t)}</p> : null}
      {confirming ? (
        <>
          <Button variant="ghost" onClick={() => setConfirming(false)}>
            {t("actions.cancel", { ns: "common" })}
          </Button>
          <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate(preview.application_id)}>
            {t("previews.confirmRemove")}
          </Button>
        </>
      ) : (
        <Button variant="ghost" disabled={preview.removing} onClick={() => setConfirming(true)}>
          {t("previews.remove")}
        </Button>
      )}
    </div>
  );
}

function PreviewRow({ parentId, preview }: { parentId: string; preview: Preview }) {
  const { t } = useTranslation("applications");
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex min-w-0 flex-1 items-start gap-3">
        <span className="w-24 shrink-0">
          <PreviewStatus preview={preview} />
        </span>
        <div className="flex min-w-0 flex-col gap-1">
          <p className="truncate font-medium text-text">
            <span className="mr-2 text-subtle">#{preview.number}</span>
            {preview.title}
          </p>
          <p className="truncate font-mono text-[12px] text-subtle">
            {preview.branch} · {preview.commit_sha.slice(0, 7)}
          </p>
          <p className="flex flex-wrap gap-x-4 gap-y-1 text-[13px]">
            {preview.url ? (
              <a href={preview.url} target="_blank" rel="noreferrer" className={LINK}>
                {t("previews.open")}
              </a>
            ) : null}
            <a href={preview.web_url} target="_blank" rel="noreferrer" className={LINK}>
              {t("previews.pullRequest")}
            </a>
            <Link to="/applications/$applicationId" params={{ applicationId: preview.application_id }} className={LINK}>
              {t("previews.details")}
            </Link>
          </p>
        </div>
      </div>
      <RemoveButton parentId={parentId} preview={preview} />
    </li>
  );
}

export function PreviewList({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const previews = useQuery(previewsQuery(applicationId));
  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("previews.title")}</h2>
        <p className="max-w-2xl text-muted">{t("previews.description")}</p>
      </header>
      {previews.isError ? <InlineAlert tone="danger">{errorMessage(previews.error, t)}</InlineAlert> : null}
      <div className="overflow-hidden rounded-panel border border-border bg-surface">
        {previews.isPending ? <div aria-hidden className="skeleton m-4 h-10" /> : null}
        {previews.data?.length === 0 ? <p className="px-4 py-6 text-muted">{t("previews.empty")}</p> : null}
        <ul>
          {previews.data?.map((preview) => (
            <PreviewRow key={preview.application_id} parentId={applicationId} preview={preview} />
          ))}
        </ul>
      </div>
    </section>
  );
}

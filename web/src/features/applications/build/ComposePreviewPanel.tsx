import { FileCodeIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { useComposePreview } from "../api";

export function ComposePreviewPanel({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const preview = useComposePreview(applicationId);

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h2 className="flex items-center gap-2 text-lg text-text">
            <FileCodeIcon size={18} aria-hidden />
            {t("composePreview.title")}
          </h2>
          <p className="max-w-2xl text-muted">{t("composePreview.description")}</p>
        </div>
        <Button variant="secondary" busy={preview.isPending} onClick={() => preview.mutate()}>
          {t("composePreview.show")}
        </Button>
      </header>
      {preview.isError ? <InlineAlert tone="danger">{errorMessage(preview.error, t)}</InlineAlert> : null}
      {preview.data ? (
        <pre
          tabIndex={0}
          aria-label={t("composePreview.title")}
          className="max-h-[32rem] overflow-auto rounded-panel border border-border bg-surface p-4 font-mono text-[12px] text-text"
        >
          {preview.data.document}
        </pre>
      ) : null}
    </section>
  );
}

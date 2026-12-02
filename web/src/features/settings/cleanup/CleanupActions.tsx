import { useState } from "react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { CLEANUP_SCOPES, useRunCleanup, type CleanupScope } from "./api";

export function CleanupActions({ busy }: { busy: boolean }) {
  const { t } = useTranslation("settings");
  const run = useRunCleanup();
  const [confirming, setConfirming] = useState<CleanupScope | null>(null);
  const start = (scope: CleanupScope): void => run.mutate([scope], { onSettled: () => setConfirming(null) });

  return (
    <div className="flex flex-col gap-3">
      <h3 className="font-medium text-text">{t("cleanup.now")}</h3>
      {run.isError ? <InlineAlert tone="danger">{errorMessage(run.error, t)}</InlineAlert> : null}
      <div className="flex flex-wrap gap-2">
        {CLEANUP_SCOPES.map((scope) =>
          confirming === scope ? (
            <Button key={scope} variant="danger" busy={run.isPending} onClick={() => start(scope)}>
              {t("cleanup.confirm", { what: t(`cleanup.buttons.${scope}`) })}
            </Button>
          ) : (
            <Button key={scope} variant="secondary" disabled={busy} onClick={() => setConfirming(scope)}>
              {t(`cleanup.buttons.${scope}`)}
            </Button>
          ),
        )}
      </div>
      {confirming ? <p className="text-muted">{t(`cleanup.scopes.${confirming}`)}</p> : null}
    </div>
  );
}

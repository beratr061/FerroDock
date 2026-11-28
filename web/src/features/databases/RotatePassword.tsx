import { useState } from "react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button } from "@/shared/ui";

import { useRotatePassword, type Database } from "./api";

export function RotatePassword({ database, onRotated }: { database: Database; onRotated: () => void }) {
  const { t } = useTranslation("databases");
  const rotate = useRotatePassword(database.id);
  const [confirming, setConfirming] = useState(false);
  const onConfirm = (): void =>
    rotate.mutate(undefined, {
      onSuccess: () => {
        setConfirming(false);
        onRotated();
      },
    });

  return (
    <div className="flex flex-col gap-2 rounded-panel border border-border bg-surface px-4 py-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex max-w-xl flex-col gap-1">
          <p className="font-medium text-text">{t("rotate.title")}</p>
          <p className="text-muted">{t(confirming ? "rotate.warning" : "rotate.description")}</p>
        </div>
        <div className="flex gap-2">
          {confirming ? (
            <>
              <Button variant="ghost" onClick={() => setConfirming(false)}>
                {t("actions.cancel", { ns: "common" })}
              </Button>
              <Button variant="danger" busy={rotate.isPending} onClick={onConfirm}>
                {t("rotate.confirm")}
              </Button>
            </>
          ) : (
            <Button variant="secondary" disabled={!database.running} onClick={() => setConfirming(true)}>
              {t("rotate.action")}
            </Button>
          )}
        </div>
      </div>
      {rotate.isSuccess && !confirming ? <p className="text-[13px] text-muted">{t("rotate.done")}</p> : null}
      {rotate.isError ? <p className="text-[13px] text-danger">{errorMessage(rotate.error, t)}</p> : null}
    </div>
  );
}

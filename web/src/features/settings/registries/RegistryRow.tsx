import { useState } from "react";
import { PackageIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button } from "@/shared/ui";

import { RegistryForm } from "./RegistryForm";
import { useDeleteRegistry, useTestRegistry, type Registry } from "./api";

export function RegistryRow({ registry }: { registry: Registry }) {
  const { t } = useTranslation("settings");
  const test = useTestRegistry(registry.id);
  const remove = useDeleteRegistry(registry.id);
  const [editing, setEditing] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const failure = test.error ?? remove.error;

  if (editing) {
    return (
      <li className="border-b border-border last:border-b-0">
        <RegistryForm registry={registry} onDone={() => setEditing(false)} />
      </li>
    );
  }
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex min-w-0 items-center gap-3">
        <PackageIcon size={18} aria-hidden className="shrink-0 text-muted" />
        <div className="min-w-0">
          <p className="truncate font-medium text-text">{registry.host}</p>
          <p className="truncate font-mono text-[12px] text-subtle">{registry.username}</p>
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button variant="secondary" busy={test.isPending} onClick={() => test.mutate()}>
          {t("registries.test")}
        </Button>
        <Button variant="ghost" onClick={() => setEditing(true)}>
          {t("registries.edit")}
        </Button>
        {confirming ? (
          <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate()}>
            {t("registries.confirmRemove")}
          </Button>
        ) : (
          <Button variant="ghost" onClick={() => setConfirming(true)}>
            {t("registries.remove")}
          </Button>
        )}
      </div>
      {test.isSuccess ? <p className="w-full text-[13px] text-success">{t("registries.accepted")}</p> : null}
      {failure ? <p className="w-full text-[13px] text-danger">{errorMessage(failure, t)}</p> : null}
    </li>
  );
}

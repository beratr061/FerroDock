import { useState } from "react";
import { PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { RegistryForm } from "./RegistryForm";
import { RegistryRow } from "./RegistryRow";
import { registriesQuery } from "./api";

export function RegistriesPage() {
  const { t } = useTranslation("settings");
  const registries = useQuery(registriesQuery);
  const [adding, setAdding] = useState(false);
  const empty = registries.data?.length === 0 && !adding;

  return (
    <section className="flex flex-col gap-5">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex max-w-xl flex-col gap-1">
          <h2 className="text-lg text-text">{t("registries.title")}</h2>
          <p className="text-muted">{t("registries.description")}</p>
        </div>
        {adding ? null : (
          <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setAdding(true)}>
            {t("registries.new")}
          </Button>
        )}
      </header>
      {registries.isError ? <InlineAlert tone="danger">{errorMessage(registries.error, t)}</InlineAlert> : null}
      <div className="overflow-hidden rounded-panel border border-border bg-surface">
        {adding ? <RegistryForm onDone={() => setAdding(false)} /> : null}
        {registries.isPending ? <div aria-hidden className="skeleton m-4 h-10" /> : null}
        {empty ? <p className="px-4 py-6 text-muted">{t("registries.empty")}</p> : null}
        <ul>
          {registries.data?.map((registry) => (
            <RegistryRow key={registry.id} registry={registry} />
          ))}
        </ul>
      </div>
    </section>
  );
}

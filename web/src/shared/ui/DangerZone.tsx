import type { ReactNode } from "react";

import { useTranslation } from "../i18n";

export function DangerZone({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("dangerZone")}</h2>
      <div className="flex flex-col gap-3 rounded-panel border border-danger-border bg-surface p-4">{children}</div>
    </section>
  );
}

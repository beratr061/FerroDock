import { PlusIcon } from "@phosphor-icons/react";
import { useNavigate } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui";

const STEPS = ["project", "service", "domain"] as const;

export function FirstSteps() {
  const { t } = useTranslation("overview");
  const navigate = useNavigate();
  return (
    <section className="enter-settle flex flex-col gap-5 rounded-panel border border-border bg-surface p-5">
      <div className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("firstSteps.title")}</h2>
        <p className="max-w-2xl text-muted">{t("firstSteps.description")}</p>
      </div>
      <ol className="grid gap-5 md:grid-cols-3">
        {STEPS.map((step, index) => (
          <li key={step} className="flex gap-3">
            <span
              aria-hidden
              className="grid size-6 shrink-0 place-items-center rounded-full border border-border-strong text-[12px] text-muted tabular-nums"
            >
              {index + 1}
            </span>
            <div className="flex flex-col gap-0.5">
              <p className="font-medium text-text">{t(`firstSteps.${step}.title`)}</p>
              <p className="text-[13px] text-muted">{t(`firstSteps.${step}.description`)}</p>
            </div>
          </li>
        ))}
      </ol>
      <Button
        className="w-fit"
        icon={<PlusIcon size={16} weight="bold" aria-hidden />}
        onClick={() => void navigate({ to: "/projects", search: { create: true } })}
      >
        {t("firstSteps.action")}
      </Button>
    </section>
  );
}

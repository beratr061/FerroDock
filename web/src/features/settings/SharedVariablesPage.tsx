import { useTranslation } from "@/shared/i18n";
import { SharedVariablesPanel } from "@/shared/variables";

export function SharedVariablesPage() {
  const { t } = useTranslation("variables");
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("shared.title")}</h2>
      <SharedVariablesPanel owner={{ scope: "organization" }} />
    </section>
  );
}

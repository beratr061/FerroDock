import { Link, Outlet } from "@tanstack/react-router";
import { useTranslation } from "@/shared/i18n";
import { useMembership } from "@/shared/session";

const SECTIONS = [
  { to: "/settings/api-keys", key: "apiKeys" },
  { to: "/settings/appearance", key: "appearance" },
  { to: "/settings/audit", key: "audit" },
  { to: "/settings/backups", key: "backups", panel: true },
  { to: "/settings/cleanup", key: "cleanup", panel: true },
  { to: "/settings/git", key: "git" },
  { to: "/settings/notifications", key: "notifications" },
  { to: "/settings/security", key: "security" },
  { to: "/settings/variables", key: "sharedVariables" },
  { to: "/settings/storage", key: "storage" },
  { to: "/settings/team", key: "team" },
  { to: "/settings/updates", key: "updates", panel: true },
] as const;

export function SettingsLayout() {
  const { t } = useTranslation("settings");
  const ownsPanel = useMembership()?.owns_panel !== false;
  const sections = SECTIONS.filter((section) => ownsPanel || !("panel" in section));
  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-xl text-text">{t("title")}</h1>
      <div className="grid gap-8 md:grid-cols-[180px_minmax(0,1fr)]">
        <nav aria-label={t("title")} className="flex gap-1 overflow-x-auto md:flex-col">
          {sections.map((section) => (
            <Link
              key={section.to}
              to={section.to}
              className="press rounded-control px-2.5 py-1.5 whitespace-nowrap text-muted hover:bg-surface-raised hover:text-text"
              activeProps={{ className: "bg-surface-hover text-text font-medium" }}
            >
              {t(`${section.key}.title`)}
            </Link>
          ))}
        </nav>
        <Outlet />
      </div>
    </div>
  );
}

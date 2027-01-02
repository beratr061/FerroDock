import { Link, Outlet } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { useMembership } from "@/shared/session";

const GROUPS = [
  {
    key: "account",
    sections: [
      { to: "/settings/account", key: "account" },
      { to: "/settings/appearance", key: "appearance" },
      { to: "/settings/security", key: "security" },
    ],
  },
  {
    key: "organization",
    sections: [
      { to: "/settings/team", key: "team" },
      { to: "/settings/git", key: "git" },
      { to: "/settings/registries", key: "registries" },
      { to: "/settings/variables", key: "sharedVariables" },
      { to: "/settings/notifications", key: "notifications" },
      { to: "/settings/storage", key: "storage" },
      { to: "/settings/api-keys", key: "apiKeys" },
      { to: "/settings/audit", key: "audit" },
    ],
  },
  {
    key: "panel",
    sections: [
      { to: "/settings/backups", key: "backups" },
      { to: "/settings/cleanup", key: "cleanup" },
      { to: "/settings/updates", key: "updates" },
    ],
  },
] as const;

export function SettingsLayout() {
  const { t } = useTranslation("settings");
  const ownsPanel = useMembership()?.owns_panel !== false;
  const groups = GROUPS.filter((group) => ownsPanel || group.key !== "panel");
  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-xl text-text">{t("title")}</h1>
      <div className="grid gap-8 md:grid-cols-[200px_minmax(0,1fr)]">
        <nav aria-label={t("title")} className="relative flex gap-1 overflow-x-auto md:flex-col md:gap-5">
          {groups.map((group) => (
            <section key={group.key} aria-labelledby={`settings-${group.key}`} className="flex gap-1 md:flex-col md:gap-0.5">
              <h2 id={`settings-${group.key}`} className="sr-only text-[12px] text-subtle md:not-sr-only md:px-2.5 md:pb-1">
                {t(`groups.${group.key}`)}
              </h2>
              {group.sections.map((section) => (
                <Link
                  key={section.to}
                  to={section.to}
                  className="press rounded-control px-2.5 py-1.5 whitespace-nowrap text-muted hover:bg-surface-raised hover:text-text"
                  activeProps={{ className: "bg-surface-hover text-text font-medium" }}
                >
                  {t(`${section.key}.title`)}
                </Link>
              ))}
            </section>
          ))}
        </nav>
        <Outlet />
      </div>
    </div>
  );
}

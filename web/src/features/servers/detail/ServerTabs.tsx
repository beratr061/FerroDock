import type { Icon } from "@phosphor-icons/react";
import { ChartLineIcon, ClockIcon, CubeIcon, GearSixIcon, ShieldCheckIcon } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { cx } from "@/shared/lib/cx";

import { visibleTabs, type ServerTab } from "./tabs";

const ICONS: Record<ServerTab, Icon> = {
  containers: CubeIcon,
  usage: ChartLineIcon,
  tasks: ClockIcon,
  security: ShieldCheckIcon,
  settings: GearSixIcon,
};

interface ServerTabsProps {
  serverId: string;
  active: ServerTab;
  owner: boolean;
}

export function ServerTabs({ serverId, active, owner }: ServerTabsProps) {
  const { t } = useTranslation("servers");
  return (
    <nav aria-label={t("tabs.label")} className="-mx-1 overflow-x-auto overflow-y-hidden border-b border-border">
      <div role="tablist" className="flex w-max gap-1 px-1 pb-3">
        {visibleTabs(owner).map((tab) => {
          const TabIcon = ICONS[tab];
          return (
            <Link
              key={tab}
              role="tab"
              aria-selected={tab === active}
              to="/servers/$serverId"
              params={{ serverId }}
              search={{ tab }}
              replace
              className={cx(
                "press flex items-center gap-2 rounded-pill px-3.5 py-1.5 font-medium whitespace-nowrap transition-colors duration-150",
                tab === active ? "bg-surface-raised text-text" : "text-subtle hover:text-text",
              )}
            >
              <TabIcon size={16} aria-hidden />
              {t(`tabs.${tab}`)}
            </Link>
          );
        })}
      </div>
    </nav>
  );
}

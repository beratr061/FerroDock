import { useEffect, useRef } from "react";
import type { Icon } from "@phosphor-icons/react";
import {
  ArrowsLeftRightIcon,
  BracketsCurlyIcon,
  ChartLineIcon,
  ClockIcon,
  GearSixIcon,
  GitPullRequestIcon,
  GlobeIcon,
  HardDrivesIcon,
  RocketLaunchIcon,
  ScrollIcon,
} from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { cx } from "@/shared/lib/cx";

import type { ApplicationTab } from "./tabs";

const ICONS: Record<ApplicationTab, Icon> = {
  deployments: RocketLaunchIcon,
  logs: ScrollIcon,
  usage: ChartLineIcon,
  requests: ArrowsLeftRightIcon,
  environment: BracketsCurlyIcon,
  domains: GlobeIcon,
  previews: GitPullRequestIcon,
  storage: HardDrivesIcon,
  tasks: ClockIcon,
  settings: GearSixIcon,
};

interface ApplicationTabsProps {
  applicationId: string;
  tabs: readonly ApplicationTab[];
  active: ApplicationTab;
}

export function ApplicationTabs({ applicationId, tabs, active }: ApplicationTabsProps) {
  const { t } = useTranslation("applications");
  const strip = useRef<HTMLElement>(null);

  useEffect(() => {
    strip.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active]);

  return (
    <nav ref={strip} aria-label={t("tabs.label")} className="-mx-1 overflow-x-auto overflow-y-hidden border-b border-border">
      <div role="tablist" className="flex w-max gap-1 px-1 pb-3">
        {tabs.map((tab) => {
          const TabIcon = ICONS[tab];
          const selected = tab === active;
          return (
            <Link
              key={tab}
              role="tab"
              aria-selected={selected}
              to="/applications/$applicationId"
              params={{ applicationId }}
              search={{ tab }}
              replace
              className={cx(
                "press flex items-center gap-2 rounded-pill px-3.5 py-1.5 font-medium whitespace-nowrap transition-colors duration-150",
                selected ? "bg-surface-raised text-text" : "text-subtle hover:text-text",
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

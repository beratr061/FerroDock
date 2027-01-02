import type { Icon } from "@phosphor-icons/react";
import {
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

import { useTranslation } from "@/shared/i18n";
import { TabStrip } from "@/shared/ui";

import type { ApplicationTab } from "./tabs";

const ICONS: Record<ApplicationTab, Icon> = {
  deployments: RocketLaunchIcon,
  logs: ScrollIcon,
  monitoring: ChartLineIcon,
  environment: BracketsCurlyIcon,
  domains: GlobeIcon,
  previews: GitPullRequestIcon,
  storage: HardDrivesIcon,
  tasks: ClockIcon,
  settings: GearSixIcon,
};

interface ApplicationTabsProps {
  tabs: readonly ApplicationTab[];
  active: ApplicationTab;
}

export function ApplicationTabs({ tabs, active }: ApplicationTabsProps) {
  const { t } = useTranslation("applications");
  const items = tabs.map((value) => ({ value, Icon: ICONS[value], label: t(`tabs.${value}`) }));
  return <TabStrip label={t("tabs.label")} tabs={items} active={active} />;
}

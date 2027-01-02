import type { Icon } from "@phosphor-icons/react";
import { ChartLineIcon, ClockIcon, CubeIcon, GearSixIcon, ShieldCheckIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { TabStrip } from "@/shared/ui";

import { visibleTabs, type ServerTab } from "./tabs";

const ICONS: Record<ServerTab, Icon> = {
  containers: CubeIcon,
  usage: ChartLineIcon,
  tasks: ClockIcon,
  security: ShieldCheckIcon,
  settings: GearSixIcon,
};

export function ServerTabs({ active, owner }: { active: ServerTab; owner: boolean }) {
  const { t } = useTranslation("servers");
  const tabs = visibleTabs(owner).map((value) => ({ value, Icon: ICONS[value], label: t(`tabs.${value}`) }));
  return <TabStrip label={t("tabs.label")} tabs={tabs} active={active} />;
}

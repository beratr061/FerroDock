import { BracketsCurlyIcon, GearSixIcon, PackageIcon, TreeStructureIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { TabStrip } from "@/shared/ui";

const TABS = [
  { value: "services", Icon: PackageIcon },
  { value: "environments", Icon: TreeStructureIcon },
  { value: "variables", Icon: BracketsCurlyIcon },
  { value: "settings", Icon: GearSixIcon },
] as const;

export type ProjectTab = (typeof TABS)[number]["value"];

export function projectTab(value: string | undefined): ProjectTab {
  return TABS.find((tab) => tab.value === value)?.value ?? "services";
}

export function ProjectTabs({ active }: { active: ProjectTab }) {
  const { t } = useTranslation("projects");
  const tabs = TABS.map(({ value, Icon }) => ({ value, Icon, label: t(`tabs.${value}`) }));
  return <TabStrip label={t("tabs.label")} tabs={tabs} active={active} />;
}

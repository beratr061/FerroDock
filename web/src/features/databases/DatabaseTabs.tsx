import { ArchiveIcon, GearSixIcon, PlugsConnectedIcon, ScrollIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { TabStrip } from "@/shared/ui";

const TABS = [
  { value: "overview", Icon: PlugsConnectedIcon },
  { value: "logs", Icon: ScrollIcon },
  { value: "backups", Icon: ArchiveIcon },
  { value: "settings", Icon: GearSixIcon },
] as const;

export type DatabaseTab = (typeof TABS)[number]["value"];

export function databaseTab(value: string | undefined): DatabaseTab {
  return TABS.find((tab) => tab.value === value)?.value ?? "overview";
}

export function DatabaseTabs({ active }: { active: DatabaseTab }) {
  const { t } = useTranslation("databases");
  const tabs = TABS.map(({ value, Icon }) => ({ value, Icon, label: t(`tabs.${value}`) }));
  return <TabStrip label={t("tabs.label")} tabs={tabs} active={active} />;
}

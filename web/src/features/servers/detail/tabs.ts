export const SERVER_TABS = ["containers", "usage", "tasks", "security", "settings"] as const;

export type ServerTab = (typeof SERVER_TABS)[number];

const SHARED_TABS: ServerTab[] = ["containers", "usage"];

export function visibleTabs(owner: boolean): readonly ServerTab[] {
  return owner ? SERVER_TABS : SHARED_TABS;
}

export function serverTab(value: string | undefined, owner: boolean): ServerTab {
  return visibleTabs(owner).find((tab) => tab === value) ?? "containers";
}

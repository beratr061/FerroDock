export const SERVER_TABS = ["containers", "tasks", "security", "settings"] as const;

export type ServerTab = (typeof SERVER_TABS)[number];

export function serverTab(value: string | undefined): ServerTab {
  return SERVER_TABS.find((tab) => tab === value) ?? "containers";
}

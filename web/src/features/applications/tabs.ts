export const APPLICATION_TABS = ["deployments", "logs", "usage", "requests", "environment", "domains", "storage", "tasks", "settings"] as const;

export type ApplicationTab = (typeof APPLICATION_TABS)[number];

export function applicationTab(value: string | undefined): ApplicationTab {
  return APPLICATION_TABS.find((tab) => tab === value) ?? "deployments";
}

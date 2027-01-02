import type { Application } from "./api";

const APPLICATION_TABS = [
  "deployments",
  "logs",
  "monitoring",
  "environment",
  "domains",
  "previews",
  "storage",
  "tasks",
  "settings",
] as const;

export type ApplicationTab = (typeof APPLICATION_TABS)[number];

const PREVIEW_TABS: readonly ApplicationTab[] = ["deployments", "logs", "monitoring"];

const FORMER_NAMES: Record<string, ApplicationTab> = { usage: "monitoring", requests: "monitoring" };

export function tabsOf(application: Pick<Application, "preview_of" | "source">): readonly ApplicationTab[] {
  if (application.preview_of) {
    return PREVIEW_TABS;
  }
  return application.source.kind === "git" ? APPLICATION_TABS : APPLICATION_TABS.filter((tab) => tab !== "previews");
}

export function applicationTab(value: string | undefined, tabs: readonly ApplicationTab[]): ApplicationTab {
  const wanted = value === undefined ? undefined : (FORMER_NAMES[value] ?? value);
  return tabs.find((tab) => tab === wanted) ?? "deployments";
}

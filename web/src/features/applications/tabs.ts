import type { Application } from "./api";

const APPLICATION_TABS = [
  "deployments",
  "logs",
  "usage",
  "requests",
  "environment",
  "domains",
  "previews",
  "storage",
  "tasks",
  "settings",
] as const;

export type ApplicationTab = (typeof APPLICATION_TABS)[number];

const PREVIEW_TABS: readonly ApplicationTab[] = ["deployments", "logs", "usage", "requests"];

export function tabsOf(application: Pick<Application, "preview_of" | "source">): readonly ApplicationTab[] {
  if (application.preview_of) {
    return PREVIEW_TABS;
  }
  return application.source.kind === "git" ? APPLICATION_TABS : APPLICATION_TABS.filter((tab) => tab !== "previews");
}

export function applicationTab(value: string | undefined, tabs: readonly ApplicationTab[]): ApplicationTab {
  return tabs.find((tab) => tab === value) ?? "deployments";
}

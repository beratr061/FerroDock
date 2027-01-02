import type { QueryClient } from "@tanstack/react-query";
import { createRoute, createRouter, lazyRouteComponent } from "@tanstack/react-router";

import { settingsTree } from "./settingsRoutes";
import { appRoute, inviteRoute, rootRoute, setupRoute, signInRoute, textParams } from "./shellRoutes";

const indexRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/",
  component: lazyRouteComponent(() => import("@/features/overview"), "OverviewPage"),
});

const projectsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/projects",
  validateSearch: (search: Record<string, unknown>): { create?: boolean } => (search.create === true ? { create: true } : {}),
  component: lazyRouteComponent(() => import("@/features/projects"), "ProjectsPage"),
});

const projectDetailRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/projects/$projectId",
  validateSearch: (search: Record<string, unknown>) => textParams(search, "tab", "environment"),
  component: lazyRouteComponent(() => import("./pages/ProjectWorkspace"), "ProjectWorkspace"),
});

const templatesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/projects/$projectId/templates",
  validateSearch: (search: Record<string, unknown>) => textParams(search, "environment", "template"),
  component: lazyRouteComponent(() => import("@/features/templates"), "TemplatesPage"),
});

const applicationRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/applications/$applicationId",
  validateSearch: (search: Record<string, unknown>) => textParams(search, "tab", "deployment"),
  component: lazyRouteComponent(() => import("@/features/applications"), "ApplicationPage"),
});

const databaseRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/databases/$databaseId",
  validateSearch: (search: Record<string, unknown>) => textParams(search, "tab"),
  component: lazyRouteComponent(() => import("@/features/databases"), "DatabasePage"),
});

const serversRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/servers",
  component: lazyRouteComponent(() => import("@/features/servers"), "ServersPage"),
});

const serverRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/servers/$serverId",
  validateSearch: (search: Record<string, unknown>) => textParams(search, "tab"),
  component: lazyRouteComponent(() => import("@/features/servers"), "ServerPage"),
});

const routeTree = rootRoute.addChildren([
  setupRoute,
  signInRoute,
  inviteRoute,
  appRoute.addChildren([
    indexRoute,
    projectsRoute,
    projectDetailRoute,
    templatesRoute,
    applicationRoute,
    databaseRoute,
    serversRoute,
    serverRoute,
    settingsTree,
  ]),
]);

export function buildRouter(queryClient: QueryClient) {
  return createRouter({
    routeTree,
    context: { queryClient },
    defaultPreload: "intent",
    defaultViewTransition: true,
    scrollRestoration: true,
  });
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof buildRouter>;
  }
}

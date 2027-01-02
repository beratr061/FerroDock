import type { QueryClient } from "@tanstack/react-query";
import {
  createRootRouteWithContext,
  createRoute,
  createRouter,
  lazyRouteComponent,
  Outlet,
  redirect,
} from "@tanstack/react-router";

import { meQuery, setupStatusQuery } from "@/features/auth";

interface RouterContext {
  queryClient: QueryClient;
}

function textParams<K extends string>(search: Record<string, unknown>, ...names: K[]): Partial<Record<K, string>> {
  const found = names.filter((name) => typeof search[name] === "string").map((name) => [name, search[name]]);
  return Object.fromEntries(found) as Partial<Record<K, string>>;
}

const rootRoute = createRootRouteWithContext<RouterContext>()({ component: Outlet });

const setupRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/setup",
  beforeLoad: async ({ context }) => {
    const status = await context.queryClient.ensureQueryData(setupStatusQuery);
    if (!status.required) {
      throw redirect({ to: "/sign-in" });
    }
  },
  component: lazyRouteComponent(() => import("@/features/auth/pages"), "SetupPage"),
});

const signInRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/sign-in",
  beforeLoad: async ({ context }) => {
    const status = await context.queryClient.ensureQueryData(setupStatusQuery);
    if (status.required) {
      throw redirect({ to: "/setup" });
    }
  },
  component: lazyRouteComponent(() => import("@/features/auth/pages"), "SignInPage"),
});

const inviteRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/invite",
  component: lazyRouteComponent(() => import("@/features/auth/pages"), "InvitePage"),
});

const appRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "app",
  beforeLoad: async ({ context }) => {
    const status = await context.queryClient.ensureQueryData(setupStatusQuery);
    if (status.required) {
      throw redirect({ to: "/setup" });
    }
    try {
      await context.queryClient.ensureQueryData(meQuery);
    } catch {
      throw redirect({ to: "/sign-in" });
    }
  },
  component: lazyRouteComponent(() => import("./layout/AppShell"), "AppShell"),
});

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

const settingsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings",
  component: lazyRouteComponent(() => import("@/features/settings"), "SettingsLayout"),
});

const settingsIndexRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/",
  beforeLoad: () => {
    throw redirect({ to: "/settings/appearance" });
  },
});

const apiKeysRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/api-keys",
  component: lazyRouteComponent(() => import("@/features/settings"), "ApiKeysPage"),
});

const appearanceRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/appearance",
  component: lazyRouteComponent(() => import("@/features/settings"), "AppearancePage"),
});

const auditRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/audit",
  component: lazyRouteComponent(() => import("@/features/settings"), "AuditPage"),
});

const backupsRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/backups",
  component: lazyRouteComponent(() => import("@/features/settings"), "BackupsPage"),
});

const cleanupRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/cleanup",
  component: lazyRouteComponent(() => import("@/features/settings"), "CleanupPage"),
});

const gitRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/git",
  component: lazyRouteComponent(() => import("@/features/settings"), "GitPage"),
});

const notificationsRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/notifications",
  component: lazyRouteComponent(() => import("@/features/settings"), "NotificationsPage"),
});

const securityRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/security",
  component: lazyRouteComponent(() => import("@/features/settings"), "SecurityPage"),
});

const sharedVariablesRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/variables",
  component: lazyRouteComponent(() => import("@/features/settings"), "SharedVariablesPage"),
});

const storageRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/storage",
  component: lazyRouteComponent(() => import("@/features/settings"), "StoragePage"),
});

const teamRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/team",
  component: lazyRouteComponent(() => import("@/features/settings"), "TeamPage"),
});

const updatesRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/updates",
  component: lazyRouteComponent(() => import("@/features/settings"), "UpdatesPage"),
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
    settingsRoute.addChildren([settingsIndexRoute, apiKeysRoute, appearanceRoute, auditRoute, backupsRoute, cleanupRoute, gitRoute, notificationsRoute, securityRoute, sharedVariablesRoute, storageRoute, teamRoute, updatesRoute]),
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

import { createRoute, lazyRouteComponent, redirect } from "@tanstack/react-router";

import { appRoute } from "./shellRoutes";

const settingsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings",
  component: lazyRouteComponent(() => import("@/features/settings"), "SettingsLayout"),
});

const settingsIndexRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/",
  beforeLoad: () => {
    throw redirect({ to: "/settings/account" });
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

const accountRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/account",
  component: lazyRouteComponent(() => import("@/features/settings"), "AccountPage"),
});

const registriesRoute = createRoute({
  getParentRoute: () => settingsRoute,
  path: "/registries",
  component: lazyRouteComponent(() => import("@/features/settings"), "RegistriesPage"),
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

export const settingsTree = settingsRoute.addChildren([
  settingsIndexRoute,
  accountRoute,
  apiKeysRoute,
  appearanceRoute,
  auditRoute,
  backupsRoute,
  cleanupRoute,
  gitRoute,
  notificationsRoute,
  securityRoute,
  sharedVariablesRoute,
  registriesRoute,
  storageRoute,
  teamRoute,
  updatesRoute,
]);

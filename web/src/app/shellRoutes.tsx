import type { QueryClient } from "@tanstack/react-query";
import {
  createRootRouteWithContext,
  createRoute,
  lazyRouteComponent,
  Outlet,
  redirect,
} from "@tanstack/react-router";

import { meQuery, setupStatusQuery } from "@/features/auth";

interface RouterContext {
  queryClient: QueryClient;
}

export function textParams<K extends string>(search: Record<string, unknown>, ...names: K[]): Partial<Record<K, string>> {
  const found = names.filter((name) => typeof search[name] === "string").map((name) => [name, search[name]]);
  return Object.fromEntries(found) as Partial<Record<K, string>>;
}

export const rootRoute = createRootRouteWithContext<RouterContext>()({ component: Outlet });

export const setupRoute = createRoute({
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

export const signInRoute = createRoute({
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

export const inviteRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/invite",
  component: lazyRouteComponent(() => import("@/features/auth/pages"), "InvitePage"),
});

export const appRoute = createRoute({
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

import { queryOptions, useQuery } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type CurrentUser = Schemas["MeResponse"];
export type Membership = Schemas["MembershipDto"];
export type Role = Schemas["RoleDto"];

export const ROLES: Role[] = ["viewer", "developer", "admin", "owner"];

export const meQuery = queryOptions({
  queryKey: ["me"],
  queryFn: () => unwrap(api.GET("/api/v1/auth/me")),
  staleTime: 60_000,
  retry: false,
});

export function activeMembership(user: CurrentUser | undefined): Membership | undefined {
  return user?.memberships.find((membership) => membership.organization_id === user.active_organization_id);
}

export function useMembership(): Membership | undefined {
  return activeMembership(useQuery(meQuery).data);
}

export function rolesUpTo(role: Role): Role[] {
  return ROLES.slice(0, ROLES.indexOf(role) + 1);
}

export async function switchOrganization(id: string): Promise<void> {
  await unwrap(api.POST("/api/v1/organizations/{id}/switch", { params: { path: { id } } }));
  window.location.assign("/projects");
}

import { infiniteQueryOptions } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type AuditEntry = Schemas["AuditEntryDto"];

export const RESOURCE_TYPES = [
  "auth",
  "project",
  "environment",
  "application",
  "deployment",
  "domain",
  "variables",
  "runtime",
  "workload",
  "webhook",
  "git_connection",
  "preview",
  "database",
  "backup",
  "backup_policy",
  "backup_destination",
  "api_key",
  "member",
  "invitation",
  "organization",
  "terminal",
  "server",
  "ssh_key",
  "scheduled_task",
  "notification_channel",
  "registry",
  "cleanup",
  "panel",
] as const;

const PAGE_SIZE = 50;

export function auditQuery(resourceType: string) {
  return infiniteQueryOptions({
    queryKey: ["audit-logs", resourceType],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      unwrap(
        api.GET("/api/v1/audit-logs", {
          params: {
            query: {
              limit: PAGE_SIZE,
              ...(resourceType === "" ? {} : { resource_type: resourceType }),
              ...(pageParam === undefined ? {} : { before: pageParam }),
            },
          },
        }),
      ),
    getNextPageParam: (page) => page.next_before ?? undefined,
  });
}

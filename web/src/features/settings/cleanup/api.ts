import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type CleanupOverview = Schemas["CleanupOverviewDto"];
export type CleanupRun = Schemas["CleanupRunDto"];
export type CleanupScope = Schemas["CleanupScopeDto"];
export type CleanupSettings = Schemas["CleanupSettingsRequest"];

export const CLEANUP_SCOPES: CleanupScope[] = ["images", "build_cache", "containers", "networks", "volumes"];

const KEY = ["cleanup"] as const;
const ACTIVE_REFRESH_MS = 2_000;

export function isRunning(run: CleanupRun): boolean {
  return run.status === "queued" || run.status === "running";
}

export const cleanupQuery = queryOptions({
  queryKey: KEY,
  queryFn: () => unwrap(api.GET("/api/v1/system/cleanup")),
  refetchInterval: (query) => (query.state.data?.runs.some(isRunning) ? ACTIVE_REFRESH_MS : false),
});

export function useSaveCleanup() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: CleanupSettings) => unwrap(api.PUT("/api/v1/system/cleanup", { body })),
    onSuccess: (saved) => queryClient.setQueryData(cleanupQuery.queryKey, saved),
  });
}

export function useRunCleanup() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (scopes: CleanupScope[]) => unwrap(api.POST("/api/v1/system/cleanup/run", { body: { scopes } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: KEY }),
  });
}

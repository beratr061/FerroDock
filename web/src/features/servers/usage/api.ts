import { keepPreviousData, queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { pollUnlessGone } from "@/shared/api/polling";

export type Monitoring = Schemas["MonitoringDto"];
export type MonitoringSettings = Schemas["MonitoringSettingsDto"];
export type Span = Schemas["SpanDto"];

export const SPANS: Span[] = ["1h", "6h", "24h"];

const REFRESH_MS = 60_000;

function monitoringKey(server: string) {
  return ["monitoring", server] as const;
}

export function monitoringQuery(server: string, span: Span) {
  return queryOptions({
    queryKey: [...monitoringKey(server), span],
    queryFn: () => unwrap(api.GET("/api/v1/servers/{server}/monitoring", { params: { path: { server }, query: { span } } })),
    refetchInterval: ({ state }) => pollUnlessGone(state.error, REFRESH_MS),
    placeholderData: keepPreviousData,
    retry: false,
  });
}

export function useSaveMonitoring(server: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: MonitoringSettings) =>
      unwrapEmpty(api.PUT("/api/v1/servers/{server}/monitoring", { params: { path: { server } }, body })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: monitoringKey(server) }),
  });
}

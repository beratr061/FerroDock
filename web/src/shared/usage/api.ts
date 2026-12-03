import { queryOptions, type QueryClient } from "@tanstack/react-query";

import { api, unwrap } from "../api/client";
import { pollUnlessGone } from "../api/polling";
import { PANEL } from "../servers";
import type { ContainerStats, Sample } from "./samples";

export interface UsageOwner {
  kind: "application" | "database" | "server";
  id: string;
}

const REFRESH_MS = 5_000;
const KEPT_SAMPLES = 180;

function read({ kind, id }: UsageOwner): Promise<ContainerStats[]> {
  const byId = { params: { path: { id } } };
  switch (kind) {
    case "application":
      return unwrap(api.GET("/api/v1/applications/{id}/stats", byId));
    case "database":
      return unwrap(api.GET("/api/v1/databases/{id}/stats", byId));
    case "server":
      return unwrap(api.GET("/api/v1/docker/stats", { params: { query: id === PANEL ? {} : { server_id: id } } }));
  }
}

export function liveUsageQuery(owner: UsageOwner, queryClient: QueryClient) {
  const queryKey = ["usage", owner.kind, owner.id];
  return queryOptions({
    queryKey,
    queryFn: async (): Promise<Sample[]> => {
      const containers = await read(owner);
      const earlier = queryClient.getQueryData<Sample[]>(queryKey) ?? [];
      return [...earlier, { at: Date.now() / 1000, containers }].slice(-KEPT_SAMPLES);
    },
    refetchInterval: ({ state }) => pollUnlessGone(state.error, REFRESH_MS),
    structuralSharing: false,
    retry: false,
  });
}

export const LIVE_STEP_SECONDS = (REFRESH_MS / 1000) * 2;

import { queryOptions } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";
import { isActive } from "@/shared/output/status";

export type RecentDeployment = Schemas["RecentDeploymentDto"];

const RECENT_LIMIT = 10;
const ACTIVE_REFRESH_MS = 3_000;

export const recentDeploymentsQuery = queryOptions({
  queryKey: ["deployments", "recent"],
  queryFn: () => unwrap(api.GET("/api/v1/deployments", { params: { query: { limit: RECENT_LIMIT } } })),
  refetchInterval: ({ state }) =>
    state.data?.some(({ deployment }) => isActive(deployment.status)) ? ACTIVE_REFRESH_MS : false,
});

import { queryOptions } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type Server = Schemas["ServerDto"];

export const PANEL = "panel";

const PREPARING_REFRESH_MS = 2_000;
const IDLE_REFRESH_MS = 30_000;

export const serversQuery = queryOptions({
  queryKey: ["servers"],
  queryFn: () => unwrap(api.GET("/api/v1/servers")),
  refetchInterval: (query) =>
    query.state.data?.some((server) => server.status === "preparing") ? PREPARING_REFRESH_MS : IDLE_REFRESH_MS,
  retry: false,
});

import { queryOptions } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type Service = Schemas["ServiceDto"];
export type ServiceState = Schemas["ServiceStateDto"];

export const SERVICES_KEY = ["services"] as const;

const CHANGING_REFRESH_MS = 3_000;
const STEADY_REFRESH_MS = 30_000;

export const servicesQuery = queryOptions({
  queryKey: SERVICES_KEY,
  queryFn: () => unwrap(api.GET("/api/v1/services")),
  refetchInterval: ({ state }) =>
    state.data?.some((service) => service.state === "deploying") ? CHANGING_REFRESH_MS : STEADY_REFRESH_MS,
});

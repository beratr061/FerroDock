import { keepPreviousData, queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { pollUnlessGone } from "@/shared/api/polling";

export type RequestLog = Schemas["RequestLogDto"];
export type LoggedRequest = RequestLog["entries"][number];

export interface RequestFilter {
  statusClass: number | null;
  text: string;
}

const REFRESH_MS = 30_000;

function requestsKey(id: string) {
  return ["requests", id] as const;
}

export function requestsQuery(id: string, { statusClass, text }: RequestFilter) {
  const query = {
    ...(statusClass === null ? {} : { status_class: statusClass }),
    ...(text === "" ? {} : { text }),
  };
  return queryOptions({
    queryKey: [...requestsKey(id), query],
    queryFn: () => unwrap(api.GET("/api/v1/applications/{id}/requests", { params: { path: { id }, query } })),
    refetchInterval: ({ state }) => pollUnlessGone(state.error, state.data?.enabled ? REFRESH_MS : false),
    placeholderData: keepPreviousData,
    retry: false,
  });
}

export function useSwitchRequestLog(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (enabled: boolean) =>
      unwrapEmpty(api.PUT("/api/v1/applications/{id}/requests", { params: { path: { id } }, body: { enabled } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: requestsKey(id) }),
  });
}

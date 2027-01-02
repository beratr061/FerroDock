import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

export type Channel = Schemas["NotificationChannelDto"];
export type ChannelRequest = Schemas["NotificationChannelRequest"];
export type ChannelSettings = Schemas["ChannelSettingsDto"];
export type ChannelKind = ChannelSettings["kind"];

const KEY = ["notification-channels"] as const;

const byId = (id: string) => ({ params: { path: { id } } });

export const channelsQuery = queryOptions({
  queryKey: KEY,
  queryFn: () => unwrap(api.GET("/api/v1/notification-channels")),
});

function useRefreshChannels() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: KEY });
}

export function useSaveChannel(id: string | null) {
  const onSuccess = useRefreshChannels();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: ChannelRequest) =>
      id === null
        ? unwrap(api.POST("/api/v1/notification-channels", { body }))
        : unwrap(api.PUT("/api/v1/notification-channels/{id}", { ...byId(id), body })),
    onSuccess,
  });
}

export function useTestChannel(id: string) {
  const onSettled = useRefreshChannels();
  return useMutation({
    mutationFn: () => unwrapEmpty(api.POST("/api/v1/notification-channels/{id}/test", byId(id))),
    onSettled,
  });
}

export function useDeleteChannel(id: string) {
  const onSuccess = useRefreshChannels();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: () => unwrapEmpty(api.DELETE("/api/v1/notification-channels/{id}", byId(id))),
    onSuccess,
  });
}

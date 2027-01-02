import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { pollUnlessGone } from "@/shared/api/polling";
import { isRealtimeConnected } from "@/shared/realtime";
import { PANEL, serversQuery, type Server } from "@/shared/servers";

export type Container = Schemas["ContainerDto"];
export type ContainerAction = Schemas["ContainerActionDto"];
export type ServerRequest = Schemas["ServerRequest"];

const REFRESH_INTERVAL_MS = 5_000;

const byId = (id: string) => ({ params: { path: { id } } });
const serverId = (server: string): string | null => (server === PANEL ? null : server);
const onServer = (server: string) => (server === PANEL ? {} : { server_id: server });

export function engineInfoQuery(server: string) {
  return queryOptions({
    queryKey: ["docker", "info", server],
    queryFn: () => unwrap(api.GET("/api/v1/docker/info", { params: { query: onServer(server) } })),
    staleTime: 60_000,
    retry: false,
  });
}

export function containersQuery(server: string, includeStopped: boolean) {
  return queryOptions({
    queryKey: ["docker", "containers", server, includeStopped],
    queryFn: () =>
      unwrap(api.GET("/api/v1/docker/containers", { params: { query: { all: includeStopped, ...onServer(server) } } })),
    refetchInterval: ({ state }) => pollUnlessGone(state.error, isRealtimeConnected() ? false : REFRESH_INTERVAL_MS),
    retry: false,
  });
}

export function useContainerAction(server: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ reference, action }: { reference: string; action: ContainerAction }) =>
      unwrapEmpty(
        api.POST("/api/v1/docker/containers/{reference}/actions", {
          params: { path: { reference } },
          body: { action, server_id: serverId(server) },
        }),
      ),
    onSettled: () => queryClient.invalidateQueries({ queryKey: ["docker", "containers", server] }),
  });
}

export const panelTerminalQuery = queryOptions({
  queryKey: ["panel-terminal"],
  queryFn: () => unwrap(api.GET("/api/v1/panel-terminal")),
  retry: false,
});

export function useSetPanelTerminal() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (enabled: boolean) => unwrapEmpty(api.PUT("/api/v1/panel-terminal", { body: { enabled } })),
    onSuccess: (_, enabled) => queryClient.setQueryData(panelTerminalQuery.queryKey, { enabled }),
  });
}

function useRefreshServers() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: serversQuery.queryKey });
}

export function useSaveServer(id: string | null) {
  const onSuccess = useRefreshServers();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: ServerRequest): Promise<Server> =>
      id === null
        ? unwrap(api.POST("/api/v1/servers", { body }))
        : unwrap(api.PUT("/api/v1/servers/{id}", { ...byId(id), body })),
    onSuccess,
  });
}

export function useDeleteServer(id: string) {
  const onSuccess = useRefreshServers();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (abandon: boolean) =>
      unwrapEmpty(api.DELETE("/api/v1/servers/{id}", { params: { path: { id }, query: { abandon } } })),
    onSuccess,
  });
}

export function useCheckServer(id: string) {
  const onSettled = useRefreshServers();
  return useMutation({ mutationFn: () => unwrap(api.POST("/api/v1/servers/{id}/check", byId(id))), onSettled });
}

export function useSetUpServer(id: string) {
  const onSettled = useRefreshServers();
  return useMutation({
    mutationFn: (email: string) =>
      unwrap(api.POST("/api/v1/servers/{id}/setup", { ...byId(id), body: { acme_email: email.trim() || null } })),
    onSettled,
  });
}

export function useTrustHostKey(id: string) {
  const onSettled = useRefreshServers();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/v1/servers/{id}/trust-host-key", byId(id))),
    onSettled,
  });
}

export function auditQuery(server: string) {
  return queryOptions({
    queryKey: ["server-audit", server],
    queryFn: () => unwrap(api.GET("/api/v1/servers/{server}/audit", { params: { path: { server } } })),
    staleTime: Number.POSITIVE_INFINITY,
    retry: false,
  });
}

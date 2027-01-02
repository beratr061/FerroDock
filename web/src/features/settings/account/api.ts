import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { meQuery, type CurrentUser } from "@/shared/session";

export type OpenSession = Schemas["OpenSessionDto"];

export const sessionsQuery = queryOptions({
  queryKey: ["sessions"],
  queryFn: () => unwrap(api.GET("/api/v1/auth/sessions")),
});

function useStoreUser() {
  const queryClient = useQueryClient();
  return (user: CurrentUser) => queryClient.setQueryData(meQuery.queryKey, user);
}

function useRefreshSessions() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: sessionsQuery.queryKey });
}

export function useRename() {
  const storeUser = useStoreUser();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (name: string) => unwrap(api.PUT("/api/v1/auth/name", { body: { name } })),
    onSuccess: storeUser,
  });
}

export function useChangeEmail() {
  const storeUser = useStoreUser();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: Schemas["ChangeEmailRequest"]) => unwrap(api.PUT("/api/v1/auth/email", { body })),
    onSuccess: storeUser,
  });
}

export function useChangePassword() {
  const refresh = useRefreshSessions();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: Schemas["ChangePasswordRequest"]) => unwrapEmpty(api.PUT("/api/v1/auth/password", { body })),
    onSuccess: refresh,
  });
}

export function useEndSession() {
  const refresh = useRefreshSessions();
  return useMutation({
    mutationFn: (id: string) =>
      unwrapEmpty(api.DELETE("/api/v1/auth/sessions/{id}", { params: { path: { id } } })),
    onSettled: refresh,
  });
}

export function useEndOtherSessions() {
  const refresh = useRefreshSessions();
  return useMutation({
    mutationFn: () => unwrapEmpty(api.DELETE("/api/v1/auth/sessions")),
    onSuccess: refresh,
  });
}

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

const key = (applicationId: string) => ["git-credential", applicationId];

export function gitCredentialQuery(applicationId: string) {
  return queryOptions({
    queryKey: key(applicationId),
    queryFn: () =>
      unwrap(api.GET("/api/v1/applications/{id}/git-credentials", { params: { path: { id: applicationId } } })),
  });
}

export function useSaveGitCredential(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: Schemas["GitCredentialRequest"]) =>
      unwrap(api.PUT("/api/v1/applications/{id}/git-credentials", { params: { path: { id: applicationId } }, body })),
    onSuccess: (saved) => queryClient.setQueryData(key(applicationId), saved),
  });
}

export function useClearGitCredential(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: () =>
      unwrapEmpty(api.DELETE("/api/v1/applications/{id}/git-credentials", { params: { path: { id: applicationId } } })),
    onSuccess: () => queryClient.setQueryData(key(applicationId), { configured: false, username: null }),
  });
}

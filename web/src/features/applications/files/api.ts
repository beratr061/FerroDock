import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

export type ApplicationFile = Schemas["ApplicationFileDto"];

export function filesQuery(applicationId: string) {
  return queryOptions({
    queryKey: ["files", applicationId],
    queryFn: () => unwrap(api.GET("/api/v1/applications/{id}/files", { params: { path: { id: applicationId } } })),
  });
}

export function useSaveFile(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: Schemas["SaveFileRequest"]) =>
      unwrap(api.PUT("/api/v1/applications/{id}/files", { params: { path: { id: applicationId } }, body })),
    onSuccess: (files) => queryClient.setQueryData(["files", applicationId], files),
  });
}

export function useDeleteFile(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (path: string) =>
      unwrapEmpty(
        api.DELETE("/api/v1/applications/{id}/files", { params: { path: { id: applicationId }, query: { path } } }),
      ),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["files", applicationId] }),
  });
}

export function useReadFile(applicationId: string) {
  return useMutation({
    mutationFn: (path: string) =>
      unwrap(
        api.POST("/api/v1/applications/{id}/files/read", { params: { path: { id: applicationId }, query: { path } } }),
      ),
  });
}

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { pollUnlessGone } from "@/shared/api/polling";

export type Preview = Schemas["PreviewDto"];
export type PreviewSettings = Schemas["PreviewSettingsDto"];

const REFRESH_MS = 5_000;

function listKey(applicationId: string) {
  return ["previews", applicationId] as const;
}

function settingsKey(applicationId: string) {
  return ["preview-settings", applicationId] as const;
}

export function previewsQuery(applicationId: string) {
  return queryOptions({
    queryKey: listKey(applicationId),
    queryFn: () =>
      unwrap(api.GET("/api/v1/applications/{id}/previews", { params: { path: { id: applicationId } } })),
    refetchInterval: ({ state }) => pollUnlessGone(state.error, REFRESH_MS),
  });
}

export function previewSettingsQuery(applicationId: string) {
  return queryOptions({
    queryKey: settingsKey(applicationId),
    queryFn: () =>
      unwrap(api.GET("/api/v1/applications/{id}/preview-settings", { params: { path: { id: applicationId } } })),
  });
}

export function useSavePreviewSettings(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: PreviewSettings) =>
      unwrap(
        api.PUT("/api/v1/applications/{id}/preview-settings", { params: { path: { id: applicationId } }, body }),
      ),
    onSuccess: (saved) => queryClient.setQueryData(settingsKey(applicationId), saved),
  });
}

export function useRemovePreview(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (id: string) => unwrapEmpty(api.DELETE("/api/v1/previews/{id}", { params: { path: { id } } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: listKey(applicationId) }),
  });
}

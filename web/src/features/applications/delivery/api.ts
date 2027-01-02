import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type DeploySettings = Schemas["DeploySettingsDto"];

export function deploySettingsQuery(applicationId: string) {
  return queryOptions({
    queryKey: ["deploy-settings", applicationId],
    queryFn: () =>
      unwrap(api.GET("/api/v1/applications/{id}/deploy-settings", { params: { path: { id: applicationId } } })),
  });
}

export function useSaveDeploySettings(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: DeploySettings) =>
      unwrap(api.PUT("/api/v1/applications/{id}/deploy-settings", { params: { path: { id: applicationId } }, body })),
    onSuccess: (saved) => queryClient.setQueryData(["deploy-settings", applicationId], saved),
  });
}

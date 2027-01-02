import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type WorkloadSettings = Schemas["WorkloadSettingsDto"];
export type HealthKind = Schemas["HealthKindDto"];

export function workloadQuery(applicationId: string) {
  return queryOptions({
    queryKey: ["workload", applicationId],
    queryFn: () =>
      unwrap(api.GET("/api/v1/applications/{id}/workload", { params: { path: { id: applicationId } } })),
  });
}

export function useSaveWorkload(applicationId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: WorkloadSettings) =>
      unwrap(api.PUT("/api/v1/applications/{id}/workload", { params: { path: { id: applicationId } }, body })),
    onSuccess: (saved) => queryClient.setQueryData(["workload", applicationId], saved),
  });
}

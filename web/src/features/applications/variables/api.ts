import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap } from "@/shared/api/client";
import type { VariableInput } from "@/shared/variables";

export function variablesQuery(applicationId: string, preview: boolean) {
  return queryOptions({
    queryKey: ["variables", applicationId, { preview }],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/applications/{id}/variables", { params: { path: { id: applicationId }, query: { preview } } }),
      ),
  });
}

export function useSaveVariables(applicationId: string, preview: boolean) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (variables: VariableInput[]) =>
      unwrap(
        api.PUT("/api/v1/applications/{id}/variables", {
          params: { path: { id: applicationId }, query: { preview } },
          body: { variables },
        }),
      ),
    onSuccess: (saved) => queryClient.setQueryData(variablesQuery(applicationId, preview).queryKey, saved),
  });
}

export async function revealVariable(applicationId: string, preview: boolean, key: string): Promise<string> {
  const revealed = await unwrap(
    api.POST("/api/v1/applications/{id}/variables/{key}/reveal", {
      params: { path: { id: applicationId, key }, query: { preview } },
    }),
  );
  return revealed.value;
}

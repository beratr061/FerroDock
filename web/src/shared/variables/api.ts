import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap } from "@/shared/api/client";

import type { VariableInput } from "./types";

export type SharedOwner = { scope: "organization" } | { scope: "project" | "environment"; owner_id: string };

function queryKey(owner: SharedOwner) {
  return ["shared-variables", owner.scope, "owner_id" in owner ? owner.owner_id : ""];
}

export function sharedVariablesQuery(owner: SharedOwner) {
  return queryOptions({
    queryKey: queryKey(owner),
    queryFn: () => unwrap(api.GET("/api/v1/shared-variables", { params: { query: owner } })),
  });
}

export function useSaveSharedVariables(owner: SharedOwner) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (variables: VariableInput[]) =>
      unwrap(api.PUT("/api/v1/shared-variables", { params: { query: owner }, body: { variables } })),
    onSuccess: (saved) => queryClient.setQueryData(queryKey(owner), saved),
  });
}

export async function revealSharedVariable(owner: SharedOwner, key: string): Promise<string> {
  const revealed = await unwrap(
    api.POST("/api/v1/shared-variables/{key}/reveal", { params: { path: { key }, query: owner } }),
  );
  return revealed.value;
}

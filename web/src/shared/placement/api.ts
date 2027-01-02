import { useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap } from "@/shared/api/client";

export type ResourceKind = "application" | "database";

const CALLS = {
  application: {
    clone: (id: string, environmentId: string, name: string) =>
      unwrap(api.POST("/api/v1/applications/{id}/clone", { params: { path: { id } }, body: { environment_id: environmentId, name } })),
    move: (id: string, environmentId: string) =>
      unwrap(api.POST("/api/v1/applications/{id}/move", { params: { path: { id } }, body: { environment_id: environmentId } })),
  },
  database: {
    clone: (id: string, environmentId: string, name: string) =>
      unwrap(api.POST("/api/v1/databases/{id}/clone", { params: { path: { id } }, body: { environment_id: environmentId, name } })),
    move: (id: string, environmentId: string) =>
      unwrap(api.POST("/api/v1/databases/{id}/move", { params: { path: { id } }, body: { environment_id: environmentId } })),
  },
};

function useInvalidate(kind: ResourceKind) {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: [`${kind}s`] });
}

export function useCloneResource(kind: ResourceKind, id: string) {
  const invalidate = useInvalidate(kind);
  return useMutation({
    meta: { toast: "copied" },
    mutationFn: ({ environmentId, name }: { environmentId: string; name: string }): Promise<{ id: string }> =>
      CALLS[kind].clone(id, environmentId, name),
    onSuccess: invalidate,
  });
}

export function useMoveResource(kind: ResourceKind, id: string) {
  const invalidate = useInvalidate(kind);
  return useMutation({
    meta: { toast: "moved" },
    mutationFn: (environmentId: string): Promise<{ id: string }> => CALLS[kind].move(id, environmentId),
    onSuccess: invalidate,
  });
}

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

export type Registry = Schemas["RegistryDto"];
export type RegistryRequest = Schemas["RegistryRequest"];

const KEY = ["registries"] as const;

export const registriesQuery = queryOptions({
  queryKey: KEY,
  queryFn: () => unwrap(api.GET("/api/v1/registries")),
});

function useInvalidate() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: KEY });
}

function saveRegistry(id: string | undefined, body: RegistryRequest) {
  return id === undefined
    ? unwrap(api.POST("/api/v1/registries", { body }))
    : unwrap(api.PUT("/api/v1/registries/{id}", { params: { path: { id } }, body }));
}

export function useSaveRegistry(id: string | undefined) {
  const invalidate = useInvalidate();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: RegistryRequest) => saveRegistry(id, body),
    onSuccess: invalidate,
  });
}

export function useTestRegistry(id: string) {
  return useMutation({
    mutationFn: () => unwrapEmpty(api.POST("/api/v1/registries/{id}/test", { params: { path: { id } } })),
  });
}

export function useDeleteRegistry(id: string) {
  const invalidate = useInvalidate();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: () => unwrapEmpty(api.DELETE("/api/v1/registries/{id}", { params: { path: { id } } })),
    onSuccess: invalidate,
  });
}

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type Template = Schemas["TemplateDto"];
export type TemplateDetail = Schemas["TemplateDetailDto"];
export type InstallRequest = Schemas["InstallTemplateRequest"];

const HOUR = 3_600_000;

export const templatesQuery = queryOptions({
  queryKey: ["templates"],
  queryFn: () => unwrap(api.GET("/api/v1/templates")),
  staleTime: HOUR,
  retry: false,
});

export function templateQuery(id: string) {
  return queryOptions({
    queryKey: ["templates", id],
    queryFn: () => unwrap(api.GET("/api/v1/templates/{id}", { params: { path: { id } } })),
    staleTime: HOUR,
    retry: false,
  });
}

export function projectQuery(id: string) {
  return queryOptions({
    queryKey: ["projects", id],
    queryFn: () => unwrap(api.GET("/api/v1/projects/{id}", { params: { path: { id } } })),
    retry: false,
  });
}

export function useInstallTemplate(environmentId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "created" },
    mutationFn: (body: InstallRequest) =>
      unwrap(api.POST("/api/v1/environments/{id}/templates", { params: { path: { id: environmentId } }, body })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["applications"] }),
  });
}

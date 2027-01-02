import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { PROJECTS_KEY } from "@/shared/projects";

export { projectsQuery, type Environment, type Project } from "@/shared/projects";
export type Tag = Schemas["TagDto"];

export const tagsQuery = queryOptions({
  queryKey: ["tags"],
  queryFn: () => unwrap(api.GET("/api/v1/tags")),
});

export function useDeployTag() {
  return useMutation({
    mutationFn: (name: string) => unwrap(api.POST("/api/v1/tags/{name}/deploy", { params: { path: { name } } })),
  });
}

export function projectQuery(id: string) {
  return queryOptions({
    queryKey: [...PROJECTS_KEY, id],
    queryFn: () => unwrap(api.GET("/api/v1/projects/{id}", { params: { path: { id } } })),
    retry: false,
  });
}

function useInvalidateProjects() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: PROJECTS_KEY });
}

export function useCreateProject() {
  const invalidate = useInvalidateProjects();
  return useMutation({
    meta: { toast: "created" },
    mutationFn: (body: Schemas["CreateProjectRequest"]) => unwrap(api.POST("/api/v1/projects", { body })),
    onSuccess: invalidate,
  });
}

export function useUpdateProject(id: string) {
  const invalidate = useInvalidateProjects();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: Schemas["UpdateProjectRequest"]) =>
      unwrap(api.PATCH("/api/v1/projects/{id}", { params: { path: { id } }, body })),
    onSuccess: invalidate,
  });
}

export function useDeleteProject(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: () => unwrapEmpty(api.DELETE("/api/v1/projects/{id}", { params: { path: { id } } })),
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: [...PROJECTS_KEY, id] });
      return queryClient.invalidateQueries({ queryKey: PROJECTS_KEY, exact: true });
    },
  });
}

export function useAddEnvironment(projectId: string) {
  const invalidate = useInvalidateProjects();
  return useMutation({
    meta: { toast: "created" },
    mutationFn: (name: string) =>
      unwrap(
        api.POST("/api/v1/projects/{id}/environments", {
          params: { path: { id: projectId } },
          body: { name },
        }),
      ),
    onSuccess: invalidate,
  });
}

export function useRemoveEnvironment(projectId: string) {
  const invalidate = useInvalidateProjects();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (environmentId: string) =>
      unwrapEmpty(
        api.DELETE("/api/v1/projects/{id}/environments/{environment_id}", {
          params: { path: { id: projectId, environment_id: environmentId } },
        }),
      ),
    onSuccess: invalidate,
  });
}

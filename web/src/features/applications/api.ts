import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { showToast, type ToastMessage } from "@/shared/toast";

export type Application = Schemas["ApplicationDto"];
export type Environment = Schemas["EnvironmentDto"];
export type SourceRequest = Schemas["SourceRequest"];
export type Strategy = Schemas["StrategyDto"];
export type BuildKind = Schemas["BuildKindDto"];
export type BuildSuggestion = Schemas["BuildSuggestionDto"];

const ACTION_TOASTS: Record<Schemas["ApplicationActionDto"], ToastMessage> = {
  start: "started",
  stop: "stopped",
  restart: "restarted",
};

const APPLICATIONS_KEY = ["applications"] as const;

export function containersQuery(applicationId: string) {
  return queryOptions({
    queryKey: ["application-containers", applicationId],
    queryFn: () =>
      unwrap(api.GET("/api/v1/applications/{id}/containers", { params: { path: { id: applicationId } } })),
  });
}

export function applicationQuery(id: string) {
  return queryOptions({
    queryKey: [...APPLICATIONS_KEY, id],
    queryFn: () => unwrap(api.GET("/api/v1/applications/{id}", { params: { path: { id } } })),
    retry: false,
  });
}

function useInvalidateApplications() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: APPLICATIONS_KEY });
}

export function useCreateApplication(environmentId: string) {
  const invalidate = useInvalidateApplications();
  return useMutation({
    meta: { toast: "created" },
    mutationFn: (body: Schemas["CreateApplicationRequest"]) =>
      unwrap(
        api.POST("/api/v1/environments/{id}/applications", {
          params: { path: { id: environmentId } },
          body,
        }),
      ),
    onSuccess: invalidate,
  });
}

export function useUpdateApplication(id: string) {
  const invalidate = useInvalidateApplications();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: Schemas["UpdateApplicationRequest"]) =>
      unwrap(api.PATCH("/api/v1/applications/{id}", { params: { path: { id } }, body })),
    onSuccess: invalidate,
  });
}

export function useApplicationAction(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (action: Schemas["ApplicationActionDto"]) =>
      unwrapEmpty(api.POST("/api/v1/applications/{id}/actions", { params: { path: { id } }, body: { action } })),
    onSuccess: (_result, action) => {
      showToast(ACTION_TOASTS[action]);
      return queryClient.invalidateQueries({ queryKey: ["application-containers", id] });
    },
  });
}

export function useDetectBuild() {
  return useMutation({
    mutationFn: (body: Schemas["DetectBuildRequest"]) => unwrap(api.POST("/api/v1/applications/detect-build", { body })),
  });
}

export function useComposePreview(id: string) {
  return useMutation({
    mutationFn: () => unwrap(api.GET("/api/v1/applications/{id}/compose-preview", { params: { path: { id } } })),
  });
}

export function useRotateDeployKey(id: string) {
  const invalidate = useInvalidateApplications();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: () => unwrap(api.POST("/api/v1/applications/{id}/deploy-key", { params: { path: { id } } })),
    onSuccess: invalidate,
  });
}

export function useSetComposeTrust(id: string) {
  const invalidate = useInvalidateApplications();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (trusted: boolean) =>
      unwrap(api.PUT("/api/v1/applications/{id}/compose-trust", { params: { path: { id } }, body: { trusted } })),
    onSuccess: invalidate,
  });
}

export function composeContentQuery(id: string) {
  return queryOptions({
    queryKey: [...APPLICATIONS_KEY, id, "compose"],
    queryFn: () => unwrap(api.GET("/api/v1/applications/{id}/compose-content", { params: { path: { id } } })),
    retry: false,
  });
}

export function useSetTags(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (tags: string[]) => unwrap(api.PUT("/api/v1/applications/{id}/tags", { params: { path: { id } }, body: { tags } })),
    onSuccess: () =>
      Promise.all([APPLICATIONS_KEY, ["tags"]].map((queryKey) => queryClient.invalidateQueries({ queryKey }))),
  });
}

export function useDeleteApplication(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (removeData: boolean) =>
      unwrapEmpty(api.DELETE("/api/v1/applications/{id}", { params: { path: { id }, query: { remove_data: removeData } } })),
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: [...APPLICATIONS_KEY, id] });
      return queryClient.invalidateQueries({ queryKey: [...APPLICATIONS_KEY, "project"] });
    },
  });
}

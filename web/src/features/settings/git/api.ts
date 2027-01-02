import { useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { GIT_CONNECTIONS_KEY } from "@/shared/git";

export type NewGitHost = Schemas["ConnectGitHostRequest"];
export type GitHostKind = NewGitHost["kind"];

function useInvalidate() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: GIT_CONNECTIONS_KEY });
}

export function useConnectGitHost() {
  const invalidate = useInvalidate();
  return useMutation({
    meta: { toast: "created" },
    mutationFn: (body: NewGitHost) => unwrap(api.POST("/api/v1/git-connections", { body })),
    onSuccess: invalidate,
  });
}

export function useReplaceGitToken(id: string) {
  const invalidate = useInvalidate();
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (token: string) =>
      unwrapEmpty(api.PUT("/api/v1/git-connections/{id}/token", { params: { path: { id } }, body: { token } })),
    onSuccess: invalidate,
  });
}

export function useDeleteGitConnection(id: string) {
  const invalidate = useInvalidate();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: () => unwrapEmpty(api.DELETE("/api/v1/git-connections/{id}", { params: { path: { id } } })),
    onSuccess: invalidate,
  });
}

export function useStartGithubApp() {
  return useMutation({
    mutationFn: (organization: string | null) =>
      unwrap(api.POST("/api/v1/git-connections/github", { body: { organization } })),
    onSuccess: ({ action, manifest }) => postManifest(action, manifest),
  });
}

export function useFinishGithubApp() {
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: (body: Schemas["FinishGithubAppRequest"]) =>
      unwrap(api.POST("/api/v1/git-connections/github/finish", { body })),
    onSuccess: invalidate,
  });
}

function postManifest(action: string, manifest: string): void {
  const form = document.createElement("form");
  const field = document.createElement("input");
  form.method = "post";
  form.action = action;
  field.type = "hidden";
  field.name = "manifest";
  field.value = manifest;
  form.append(field);
  document.body.append(form);
  form.submit();
}

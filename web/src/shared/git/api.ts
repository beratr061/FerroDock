import { queryOptions } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type GitConnection = Schemas["GitConnectionDto"];
export type GitRepository = Schemas["GitRepositoryDto"];

export const GIT_CONNECTIONS_KEY = ["git-connections"] as const;
const REPOSITORIES_STALE_MS = 60_000;

export const gitConnectionsQuery = queryOptions({
  queryKey: GIT_CONNECTIONS_KEY,
  queryFn: () => unwrap(api.GET("/api/v1/git-connections")),
  retry: false,
});

export function repositoriesQuery(connectionId: string) {
  return queryOptions({
    queryKey: [...GIT_CONNECTIONS_KEY, connectionId, "repositories"],
    queryFn: () =>
      unwrap(api.GET("/api/v1/git-connections/{id}/repositories", { params: { path: { id: connectionId } } })),
    enabled: connectionId !== "",
    staleTime: REPOSITORIES_STALE_MS,
    retry: false,
  });
}

export function branchesQuery(connectionId: string, repository: string) {
  return queryOptions({
    queryKey: [...GIT_CONNECTIONS_KEY, connectionId, "branches", repository],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/git-connections/{id}/branches", {
          params: { path: { id: connectionId }, query: { repository } },
        }),
      ),
    enabled: connectionId !== "" && repository !== "",
    staleTime: REPOSITORIES_STALE_MS,
    retry: false,
  });
}

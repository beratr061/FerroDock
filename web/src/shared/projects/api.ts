import { queryOptions } from "@tanstack/react-query";

import { api, unwrap, type Schemas } from "@/shared/api/client";

export type Project = Schemas["ProjectDto"];
export type Environment = Schemas["EnvironmentDto"];

export const PROJECTS_KEY = ["projects"] as const;

export const projectsQuery = queryOptions({
  queryKey: PROJECTS_KEY,
  queryFn: () => unwrap(api.GET("/api/v1/projects")),
});

export function pickEnvironment(environments: Environment[], wanted: string | undefined): Environment | undefined {
  return environments.find((environment) => environment.id === wanted) ?? environments[0];
}

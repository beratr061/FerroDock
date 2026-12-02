import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

import { isActive } from "../output/status";

export type ScheduledTask = Schemas["ScheduledTaskDto"];
export type TaskRequest = Schemas["ScheduledTaskRequest"];
export type TaskRun = Schemas["TaskRunDto"];

const ACTIVE_REFRESH_MS = 2_000;
const IDLE_REFRESH_MS = 30_000;

const byId = (id: string) => ({ params: { path: { id } } });

export function tasksQuery(applicationId: string) {
  return queryOptions({
    queryKey: ["tasks", applicationId],
    queryFn: () => unwrap(api.GET("/api/v1/applications/{id}/tasks", byId(applicationId))),
    refetchInterval: (query) =>
      query.state.data?.some((task) => task.last_run && isActive(task.last_run.status)) ? ACTIVE_REFRESH_MS : IDLE_REFRESH_MS,
  });
}

export function taskRunsQuery(task: ScheduledTask) {
  return queryOptions({
    queryKey: ["task-runs", task.id, task.last_run?.id, task.last_run?.status],
    queryFn: () => unwrap(api.GET("/api/v1/tasks/{id}/runs", byId(task.id))),
    placeholderData: (previous) => previous,
  });
}

export function fetchTaskLog(id: string, offset: number) {
  return unwrap(api.GET("/api/v1/task-runs/{id}/log", { params: { path: { id }, query: { offset } } }));
}

function useInvalidateTasks(applicationId: string) {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: ["tasks", applicationId] });
}

export function useSaveTask(applicationId: string, taskId: string | null) {
  const onSuccess = useInvalidateTasks(applicationId);
  return useMutation({
    mutationFn: (body: TaskRequest) =>
      taskId === null
        ? unwrap(api.POST("/api/v1/applications/{id}/tasks", { ...byId(applicationId), body }))
        : unwrap(api.PUT("/api/v1/tasks/{id}", { ...byId(taskId), body })),
    onSuccess,
  });
}

export function useDeleteTask(applicationId: string) {
  const onSuccess = useInvalidateTasks(applicationId);
  return useMutation({
    mutationFn: (id: string) => unwrapEmpty(api.DELETE("/api/v1/tasks/{id}", byId(id))),
    onSuccess,
  });
}

export function useRunTask(applicationId: string) {
  const onSuccess = useInvalidateTasks(applicationId);
  return useMutation({
    mutationFn: (id: string) => unwrap(api.POST("/api/v1/tasks/{id}/run", byId(id))),
    onSuccess,
  });
}

export function useCancelTaskRun(applicationId: string) {
  const onSuccess = useInvalidateTasks(applicationId);
  return useMutation({
    mutationFn: (id: string) => unwrap(api.POST("/api/v1/task-runs/{id}/cancel", byId(id))),
    onSuccess,
  });
}

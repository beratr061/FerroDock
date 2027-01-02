import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { pollUnlessGone } from "@/shared/api/polling";

import { PANEL } from "@/shared/servers";
import { isActive } from "@/shared/output/status";

export type ScheduledTask = Schemas["ScheduledTaskDto"];
export type TaskRequest = Schemas["ScheduledTaskRequest"];
export type TaskRun = Schemas["TaskRunDto"];

export type TaskOwner = { kind: "application"; id: string; compose: boolean } | { kind: "server"; id: string };

const ACTIVE_REFRESH_MS = 2_000;
const IDLE_REFRESH_MS = 30_000;

const byId = (id: string) => ({ params: { path: { id } } });
const onServer = (server: string) => ({ params: { path: { server } } });

export function ownerId(task: ScheduledTask): string {
  return task.application_id ?? task.server_id ?? PANEL;
}

export function tasksQuery(owner: TaskOwner) {
  return queryOptions({
    queryKey: ["tasks", owner.id],
    queryFn: () =>
      owner.kind === "application"
        ? unwrap(api.GET("/api/v1/applications/{id}/tasks", byId(owner.id)))
        : unwrap(api.GET("/api/v1/servers/{server}/tasks", onServer(owner.id))),
    refetchInterval: ({ state }) => {
      const active = state.data?.some((task) => task.last_run && isActive(task.last_run.status));
      return pollUnlessGone(state.error, active ? ACTIVE_REFRESH_MS : IDLE_REFRESH_MS);
    },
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

function useInvalidateTasks(owner: string) {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: ["tasks", owner] });
}

function createTask(owner: TaskOwner, body: TaskRequest) {
  return owner.kind === "application"
    ? unwrap(api.POST("/api/v1/applications/{id}/tasks", { ...byId(owner.id), body }))
    : unwrap(api.POST("/api/v1/servers/{server}/tasks", { ...onServer(owner.id), body }));
}

export function useSaveTask(owner: TaskOwner, taskId: string | null) {
  const onSuccess = useInvalidateTasks(owner.id);
  return useMutation({
    meta: { toast: "saved" },
    mutationFn: (body: TaskRequest) =>
      taskId === null
        ? createTask(owner, body)
        : unwrap(api.PUT("/api/v1/tasks/{id}", { ...byId(taskId), body })),
    onSuccess,
  });
}

export function useDeleteTask(owner: string) {
  const onSuccess = useInvalidateTasks(owner);
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (id: string) => unwrapEmpty(api.DELETE("/api/v1/tasks/{id}", byId(id))),
    onSuccess,
  });
}

export function useRunTask(owner: string) {
  const onSuccess = useInvalidateTasks(owner);
  return useMutation({
    mutationFn: (id: string) => unwrap(api.POST("/api/v1/tasks/{id}/run", byId(id))),
    onSuccess,
  });
}

export function useCancelTaskRun(owner: string) {
  const onSuccess = useInvalidateTasks(owner);
  return useMutation({
    mutationFn: (id: string) => unwrap(api.POST("/api/v1/task-runs/{id}/cancel", byId(id))),
    onSuccess,
  });
}

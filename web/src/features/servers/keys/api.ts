import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

export type SshKey = Schemas["SshKeyDto"];
export type SshKeyRequest = Schemas["SshKeyRequest"];

export const sshKeysQuery = queryOptions({
  queryKey: ["ssh-keys"],
  queryFn: () => unwrap(api.GET("/api/v1/ssh-keys")),
  retry: false,
});

export function useAddSshKey() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "created" },
    mutationFn: (body: SshKeyRequest) => unwrap(api.POST("/api/v1/ssh-keys", { body })),
    onSuccess: (key) => {
      queryClient.setQueryData(sshKeysQuery.queryKey, (known) => [...(known ?? []), key]);
    },
  });
}

export function useDeleteSshKey() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { toast: "deleted" },
    mutationFn: (id: string) => unwrapEmpty(api.DELETE("/api/v1/ssh-keys/{id}", { params: { path: { id } } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: sshKeysQuery.queryKey }),
  });
}

export function authorizeCommand(key: SshKey): string {
  return `mkdir -p ~/.ssh && echo '${key.public_key}' >> ~/.ssh/authorized_keys && chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys`;
}

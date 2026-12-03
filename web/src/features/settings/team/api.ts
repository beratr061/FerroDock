import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

export type Member = Schemas["MemberDto"];
export type Invitation = Schemas["InvitationDto"];
export type Grant = Schemas["MemberRequest"];

export const membersQuery = queryOptions({
  queryKey: ["members"],
  queryFn: () => unwrap(api.GET("/api/v1/members")),
});

export const invitationsQuery = queryOptions({
  queryKey: ["invitations"],
  queryFn: () => unwrap(api.GET("/api/v1/invitations")),
});

export const projectNamesQuery = queryOptions({
  queryKey: ["projects"],
  queryFn: () => unwrap(api.GET("/api/v1/projects")),
});

function useTeamMutation<Input, Output>(mutationFn: (input: Input) => Promise<Output>) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn,
    onSuccess: () =>
      Promise.all(
        [membersQuery, invitationsQuery].map(({ queryKey }) => queryClient.invalidateQueries({ queryKey })),
      ),
  });
}

export function useInvite() {
  return useTeamMutation((body: Schemas["InviteRequest"]) => unwrap(api.POST("/api/v1/invitations", { body })));
}

export function useWithdrawInvitation() {
  return useTeamMutation((id: string) =>
    unwrapEmpty(api.DELETE("/api/v1/invitations/{id}", { params: { path: { id } } })),
  );
}

export function useChangeMember(id: string) {
  return useTeamMutation((body: Grant) =>
    unwrap(api.PATCH("/api/v1/members/{id}", { params: { path: { id } }, body })),
  );
}

export function useRemoveMember() {
  return useTeamMutation((id: string) =>
    unwrapEmpty(api.DELETE("/api/v1/members/{id}", { params: { path: { id } } })),
  );
}

const reopenTeam = (): void => window.location.assign("/settings/team");

function useOrganizationMutation<Output>(mutationFn: (name: string) => Promise<Output>) {
  return useMutation({ mutationFn, onSuccess: reopenTeam });
}

export function useCreateOrganization() {
  return useOrganizationMutation((name: string) => unwrap(api.POST("/api/v1/organizations", { body: { name } })));
}

export function useRenameOrganization() {
  return useOrganizationMutation((name: string) =>
    unwrapEmpty(api.PATCH("/api/v1/organizations", { body: { name } })),
  );
}

export function useDeleteOrganization() {
  return useMutation({
    mutationFn: () => unwrapEmpty(api.DELETE("/api/v1/organizations")),
    onSuccess: reopenTeam,
  });
}

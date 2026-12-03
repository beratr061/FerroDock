import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { invitationQuery, needsSecondFactor, useAcceptInvitation, type InvitationPreview } from "./api";
import { AuthLayout } from "./AuthLayout";
import { PASSWORD_MIN } from "./setupSchema";
import { TotpStep } from "./TotpStep";

const enter = (): void => window.location.assign("/projects");

interface JoinValues {
  name: string;
  password: string;
}

function JoinForm({ token, invitation, onChallenge }: {
  token: string;
  invitation: InvitationPreview;
  onChallenge: (challenge: string) => void;
}) {
  const { t, i18n } = useTranslation("auth");
  const accept = useAcceptInvitation();
  const { register, handleSubmit, formState } = useForm<JoinValues>();
  const known = invitation.account_exists;
  const onSubmit = handleSubmit(({ name, password }) =>
    accept.mutate(
      { token, password, locale: i18n.language, name: known ? null : name },
      { onSuccess: (result) => (needsSecondFactor(result) ? onChallenge(result.challenge) : enter()) },
    ),
  );

  return (
    <form className="flex flex-col gap-4" onSubmit={onSubmit} noValidate>
      {accept.isError ? <InlineAlert tone="danger">{errorMessage(accept.error, t)}</InlineAlert> : null}
      <TextField label={t("fields.email")} type="email" autoComplete="username" readOnly value={invitation.email} />
      {known ? null : (
        <TextField
          label={t("fields.name")}
          autoComplete="name"
          autoFocus
          error={formState.errors.name ? t("validation.required") : undefined}
          {...register("name", { required: !known, maxLength: 100 })}
        />
      )}
      <TextField
        label={t("fields.password")}
        type="password"
        autoComplete={known ? "current-password" : "new-password"}
        hint={t(known ? "invite.passwordKnown" : "validation.passwordMin", { min: PASSWORD_MIN })}
        error={formState.errors.password ? t("validation.required") : undefined}
        {...register("password", { required: true })}
      />
      <Button type="submit" busy={accept.isPending} className="mt-2 w-full">
        {t("invite.submit")}
      </Button>
    </form>
  );
}

export function InvitePage() {
  const { t } = useTranslation("auth");
  const [token] = useState(() => window.location.hash.slice(1));
  const invitation = useQuery(invitationQuery(token));
  const [challenge, setChallenge] = useState<string | null>(null);
  const data = invitation.data;

  if (challenge) {
    return (
      <AuthLayout title={t("totp.title")} description={t("totp.description")}>
        <TotpStep challenge={challenge} onSignedIn={enter} onRestart={() => window.location.assign("/sign-in")} />
      </AuthLayout>
    );
  }
  const role = data ? t(`roles.${data.role}`, { ns: "settings" }) : "";
  return (
    <AuthLayout
      title={data ? t("invite.title", { organization: data.organization_name }) : t("invite.loading")}
      description={data ? t("invite.description", { inviter: data.invited_by ?? data.organization_name, role }) : ""}
    >
      {invitation.isError ? <InlineAlert tone="danger">{errorMessage(invitation.error, t)}</InlineAlert> : null}
      {data ? <JoinForm token={token} invitation={data} onChallenge={setChallenge} /> : null}
    </AuthLayout>
  );
}

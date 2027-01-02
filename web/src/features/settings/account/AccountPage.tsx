import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { meQuery } from "@/shared/session";

import { PasswordForm } from "./PasswordForm";
import { EmailForm, NameForm } from "./ProfileForms";
import { SessionList } from "./SessionList";

export function AccountPage() {
  const { t } = useTranslation("settings");
  const user = useQuery(meQuery).data;
  return (
    <div className="flex flex-col gap-5">
      <header className="flex max-w-2xl flex-col gap-1">
        <h2 className="text-lg text-text">{t("account.title")}</h2>
        <p className="text-muted">{t("account.description")}</p>
      </header>
      {user ? (
        <>
          <NameForm user={user} />
          <EmailForm user={user} />
          <PasswordForm email={user.email} />
        </>
      ) : null}
      <SessionList />
    </div>
  );
}

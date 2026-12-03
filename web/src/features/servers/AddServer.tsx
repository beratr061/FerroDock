import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui";

import type { SshKey } from "./keys/api";
import { SshKeyForm } from "./keys/SshKeyForm";
import { ServerForm } from "./ServerForm";

export function AddServer({ keys, onCancel }: { keys: SshKey[]; onCancel: () => void }) {
  const { t } = useTranslation("servers");
  const navigate = useNavigate();
  const [newKeyId, setNewKeyId] = useState<string>();
  const [addingKey, setAddingKey] = useState(keys.length === 0);

  const onKeyDone = (key: SshKey | null): void => {
    if (!key && keys.length === 0) {
      onCancel();
      return;
    }
    setNewKeyId(key?.id);
    setAddingKey(false);
  };

  return (
    <div className="rounded-panel border border-border bg-surface">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3">
        <p className="text-muted">{t(addingKey ? "wizard.key" : "wizard.server")}</p>
        {addingKey ? null : (
          <Button variant="ghost" onClick={() => setAddingKey(true)}>
            {t("wizard.otherKey")}
          </Button>
        )}
      </div>
      {addingKey ? (
        <SshKeyForm onDone={onKeyDone} />
      ) : (
        <ServerForm
          server={null}
          keys={keys}
          preferredKeyId={newKeyId}
          onCancel={onCancel}
          onSaved={(server) => void navigate({ to: "/servers/$serverId", params: { serverId: server.id } })}
        />
      )}
    </div>
  );
}

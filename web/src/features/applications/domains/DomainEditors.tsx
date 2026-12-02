import { useAddDomain, useUpdateDomain, type Domain } from "./api";
import { DomainForm } from "./DomainForm";

interface AddDomainFormProps {
  applicationId: string;
  compose: boolean;
  defaultPort: string;
  suggestedHost: string | null;
  onDone: () => void;
}

export function AddDomainForm({ applicationId, compose, defaultPort, suggestedHost, onDone }: AddDomainFormProps) {
  const add = useAddDomain(applicationId);
  const submission = {
    isPending: add.isPending,
    error: add.error,
    submit: (body: Parameters<typeof add.mutate>[0], _keep: boolean, onSuccess: () => void) =>
      add.mutate(body, { onSuccess }),
  };
  return (
    <DomainForm
      compose={compose}
      defaultPort={defaultPort}
      suggestedHost={suggestedHost}
      submission={submission}
      onDone={onDone}
    />
  );
}

interface EditDomainFormProps {
  applicationId: string;
  compose: boolean;
  domain: Domain;
  onDone: () => void;
}

export function EditDomainForm({ applicationId, compose, domain, onDone }: EditDomainFormProps) {
  const update = useUpdateDomain(applicationId, domain.id);
  const submission = {
    isPending: update.isPending,
    error: update.error,
    submit: (body: Parameters<typeof update.mutate>[0], keep: boolean, onSuccess: () => void) =>
      update.mutate({ ...body, keep_basic_auth: keep }, { onSuccess }),
  };
  return <DomainForm compose={compose} domain={domain} submission={submission} onDone={onDone} />;
}

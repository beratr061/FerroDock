import type { InstallRequest, TemplateDetail } from "./api";

export interface AddressValues {
  service: string;
  path: string;
  port: string;
  host: string;
  https: boolean;
}

export interface InstallValues {
  name: string;
  serverId: string;
  addresses: AddressValues[];
  settings: { key: string; value: string }[];
}

export function installValues(detail: TemplateDetail): InstallValues {
  return {
    name: detail.template.name,
    serverId: "",
    addresses: detail.addresses.map((address) => ({
      service: address.service,
      path: address.path,
      port: address.port ? String(address.port) : "",
      host: "",
      https: true,
    })),
    settings: detail.settings.map((setting) => ({ key: setting.key, value: "" })),
  };
}

export function toInstallRequest(templateId: string, values: InstallValues): InstallRequest {
  return {
    template_id: templateId,
    name: values.name.trim(),
    server_id: values.serverId || null,
    addresses: values.addresses.map((address) => ({
      service: address.service,
      port: Number(address.port),
      path: address.path || null,
      host: address.host.trim() || null,
      https: address.https,
    })),
    settings: values.settings.filter((setting) => setting.value !== ""),
  };
}

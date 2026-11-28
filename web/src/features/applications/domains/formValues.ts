import type { Domain, DomainRequest } from "./api";

export interface DomainFormValues {
  host: string;
  port: string;
  path: string;
  https: boolean;
  externalCertificate: boolean;
  stripPrefix: boolean;
  redirectWww: boolean;
  enabled: boolean;
  service: string;
  protect: boolean;
  authUser: string;
  authPassword: string;
}

export const EMPTY_DOMAIN_FORM: DomainFormValues = {
  host: "",
  port: "80",
  path: "",
  https: true,
  externalCertificate: false,
  stripPrefix: false,
  redirectWww: false,
  enabled: true,
  service: "",
  protect: false,
  authUser: "",
  authPassword: "",
};

export function toForm(domain: Domain): DomainFormValues {
  return {
    host: domain.host,
    port: String(domain.container_port),
    path: domain.path_prefix === "/" ? "" : domain.path_prefix,
    https: domain.https,
    externalCertificate: domain.options.certificate === "external",
    stripPrefix: domain.options.strip_prefix ?? false,
    redirectWww: domain.options.redirect_www ?? false,
    enabled: domain.options.enabled ?? true,
    service: domain.service ?? "",
    protect: domain.basic_auth_user != null,
    authUser: domain.basic_auth_user ?? "",
    authPassword: "",
  };
}

export function toRequest(values: DomainFormValues, compose: boolean): DomainRequest {
  const path = values.path.trim();
  const credential = values.protect && values.authPassword !== "";
  return {
    host: values.host,
    container_port: Number(values.port),
    path_prefix: path === "" ? null : path,
    https: values.https,
    service: compose ? values.service.trim() : null,
    basic_auth: credential ? { username: values.authUser.trim(), password: values.authPassword } : null,
    options: {
      strip_prefix: path !== "" && values.stripPrefix,
      redirect_www: values.redirectWww,
      enabled: values.enabled,
      certificate: values.https && values.externalCertificate ? "external" : "letsencrypt",
    },
  };
}

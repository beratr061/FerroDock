import type { UseFormReturn } from "react-hook-form";

import type { Application, BuildKind, SourceRequest, Strategy } from "./api";

export type SourceKind = "git" | "image";

export interface SourceFormValues {
  kind: SourceKind;
  connectionId: string;
  url: string;
  branch: string;
  buildKind: BuildKind;
  buildPath: string;
  buildContext: string;
  target: string;
  submodules: boolean;
  spa: boolean;
  isolated: boolean;
  image: string;
  strategy: Strategy;
}

export type SourceForm = UseFormReturn<SourceFormValues & { name: string; description: string }>;

export const DETECTING_BUILDERS: BuildKind[] = ["railpack", "nixpacks"];

export const EMPTY_SOURCE: SourceFormValues = {
  kind: "git",
  connectionId: "",
  url: "",
  branch: "main",
  buildKind: "dockerfile",
  buildPath: "",
  buildContext: "",
  target: "",
  submodules: false,
  spa: false,
  isolated: false,
  image: "",
  strategy: "recreate",
};

function optional(value: string): string | null {
  const trimmed = value.trim();
  return trimmed === "" ? null : trimmed;
}

export function toSourceRequest(values: SourceFormValues): SourceRequest {
  if (values.kind === "image") {
    return { kind: "image", image: values.image.trim() };
  }
  return {
    kind: "git",
    connection_id: values.connectionId || null,
    url: values.url.trim(),
    branch: optional(values.branch),
    build_kind: values.buildKind,
    build_path: optional(values.buildPath),
    build_context: optional(values.buildContext),
    options: {
      target: optional(values.target),
      submodules: values.submodules,
      spa: values.spa,
      isolated: values.isolated,
    },
  };
}

export function sourceValues(application: Application): SourceFormValues {
  const source = application.source;
  if (source.kind === "image") {
    return { ...EMPTY_SOURCE, kind: "image", image: source.image, strategy: application.strategy };
  }
  return {
    ...EMPTY_SOURCE,
    connectionId: source.connection_id ?? "",
    url: source.url,
    branch: source.branch,
    buildKind: source.build_kind,
    buildPath: source.build_path,
    buildContext: source.build_context === "." ? "" : source.build_context,
    target: source.options.target ?? "",
    submodules: source.options.submodules ?? false,
    spa: source.options.spa ?? false,
    isolated: source.options.isolated ?? false,
    strategy: application.strategy,
  };
}

export function sourceSummary(application: Application): string {
  const source = application.source;
  return source.kind === "image" ? source.image : `${source.url} · ${source.branch}`;
}

export function isCompose(application: Application): boolean {
  return application.source.kind === "git" && application.source.build_kind === "compose";
}

export function defaultPort(application: Application): string {
  const source = application.source;
  return source.kind === "git" && DETECTING_BUILDERS.includes(source.build_kind) ? "3000" : "80";
}

export function isConnected(application: Application): boolean {
  return application.source.kind === "git" && Boolean(application.source.connection_id);
}

export function usesHttpsGit(application: Application): boolean {
  return application.source.kind === "git" && application.source.url.startsWith("https://");
}

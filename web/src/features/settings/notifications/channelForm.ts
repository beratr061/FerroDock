import type { Channel, ChannelKind, ChannelRequest, ChannelSettings } from "./api";
import { DEFAULT_EVENTS } from "./events";

export interface ChannelForm {
  kind: ChannelKind;
  name: string;
  secret: string;
  clearSecret: boolean;
  chatId: string;
  threadId: string;
  server: string;
  topic: string;
  url: string;
  host: string;
  port: string;
  security: "tls" | "starttls" | "none";
  username: string;
  from: string;
  to: string;
  events: string[];
  language: "en" | "tr";
  enabled: boolean;
}

export const CHANNEL_KINDS: ChannelKind[] = ["slack", "discord", "telegram", "email", "ntfy", "gotify", "webhook"];
export const OPTIONAL_SECRET_KINDS: ChannelKind[] = ["ntfy", "webhook", "email"];

const EMPTY: ChannelForm = {
  kind: "slack",
  name: "",
  secret: "",
  clearSecret: false,
  chatId: "",
  threadId: "",
  server: "",
  topic: "",
  url: "",
  host: "",
  port: "587",
  security: "starttls",
  username: "",
  from: "",
  to: "",
  events: DEFAULT_EVENTS,
  language: "en",
  enabled: true,
};

function settingsFields(settings: ChannelSettings): Partial<ChannelForm> {
  switch (settings.kind) {
    case "telegram":
      return { chatId: settings.chat_id, threadId: String(settings.thread_id ?? "") };
    case "ntfy":
      return { server: settings.server, topic: settings.topic };
    case "gotify":
      return { server: settings.server };
    case "webhook":
      return { url: settings.url };
    case "email":
      return {
        host: settings.host,
        port: String(settings.port),
        security: settings.security,
        username: settings.username ?? "",
        from: settings.from,
        to: settings.to.join(", "),
      };
    default:
      return {};
  }
}

export function toForm(channel: Channel | null, language: string): ChannelForm {
  if (!channel) {
    return { ...EMPTY, language: language === "tr" ? "tr" : "en" };
  }
  return {
    ...EMPTY,
    ...settingsFields(channel.settings),
    kind: channel.settings.kind,
    name: channel.name,
    events: channel.events,
    language: channel.language,
    enabled: channel.enabled,
  };
}

function toSettings(form: ChannelForm): ChannelSettings {
  switch (form.kind) {
    case "telegram":
      return { kind: "telegram", chat_id: form.chatId.trim(), thread_id: form.threadId.trim() ? Number(form.threadId) : null };
    case "ntfy":
      return { kind: "ntfy", server: form.server.trim(), topic: form.topic.trim() };
    case "gotify":
      return { kind: "gotify", server: form.server.trim() };
    case "webhook":
      return { kind: "webhook", url: form.url.trim() };
    case "email":
      return {
        kind: "email",
        host: form.host.trim(),
        port: Number(form.port),
        security: form.security,
        username: form.username.trim() || null,
        from: form.from.trim(),
        to: form.to.split(",").map((address) => address.trim()).filter(Boolean),
      };
    default:
      return { kind: form.kind };
  }
}

export function toRequest(form: ChannelForm): ChannelRequest {
  return {
    name: form.name.trim(),
    settings: toSettings(form),
    secret: form.clearSecret ? "" : form.secret.trim() || null,
    events: form.events,
    language: form.language,
    enabled: form.enabled,
  };
}

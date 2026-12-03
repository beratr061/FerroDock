export function repositoryUrl(baseUrl: string, path: string): string {
  return `${baseUrl.replace(/\/+$/, "")}/${path}.git`;
}

export function repositoryPath(baseUrl: string, url: string): string {
  const prefix = `${baseUrl.replace(/\/+$/, "")}/`;
  return url.startsWith(prefix) ? url.slice(prefix.length).replace(/\.git$/, "") : "";
}

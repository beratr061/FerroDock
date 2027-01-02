export type PaletteKind = "page" | "project" | "application" | "database";

export interface PaletteItem {
  id: string;
  kind: PaletteKind;
  label: string;
  detail: string;
  to: string;
}

function normalize(text: string): string {
  return text.toLocaleLowerCase().normalize("NFKD").replace(/\p{Diacritic}/gu, "");
}

function matches(item: PaletteItem, query: string): boolean {
  const words = normalize(query).split(/\s+/).filter(Boolean);
  const haystack = normalize(`${item.label} ${item.detail}`);
  return words.every((word) => haystack.includes(word));
}

function distance(item: PaletteItem, query: string): number {
  const label = normalize(item.label);
  if (label === query) {
    return 0;
  }
  return label.startsWith(query) ? 1 : 2;
}

export function search(items: PaletteItem[], query: string): PaletteItem[] {
  const wanted = normalize(query.trim());
  const found = items.filter((item) => matches(item, query));
  return wanted ? found.sort((a, b) => distance(a, wanted) - distance(b, wanted)) : found;
}

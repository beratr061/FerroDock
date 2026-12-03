import type { Template } from "./api";

function categories(template: Template): string[] {
  return template.category.split(",").map((name) => name.trim()).filter(Boolean);
}

export function categoriesOf(templates: Template[]): string[] {
  return [...new Set(templates.flatMap(categories))].sort();
}

export function visibleTemplates(templates: Template[], search: string, category: string): Template[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  return templates.filter((template) => {
    const text = [template.name, template.slogan, ...template.tags].join(" ").toLowerCase();
    return (category === "" || categories(template).includes(category)) && words.every((word) => text.includes(word));
  });
}

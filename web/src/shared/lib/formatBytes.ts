const UNITS = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"] as const;
const STEP = 1024;

export function formatBytes(bytes: number, language: string): string {
  const exponent = bytes < 1 ? 0 : Math.min(Math.floor(Math.log(bytes) / Math.log(STEP)), UNITS.length - 1);
  return new Intl.NumberFormat(language, {
    style: "unit",
    unit: UNITS[exponent] ?? "byte",
    maximumFractionDigits: 1,
  }).format(bytes / STEP ** exponent);
}

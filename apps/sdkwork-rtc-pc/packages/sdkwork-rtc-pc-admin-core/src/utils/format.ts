/**
 * Shared admin formatting helpers.
 */

export function formatDateTime(value: string | undefined | null): string {
  if (!value) {
    return "-";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return date.toLocaleString();
}

export function formatDurationMs(value: string | number | undefined | null): string {
  if (value === undefined || value === null || value === "") {
    return "-";
  }
  const ms = Number(value);
  if (!Number.isFinite(ms) || ms < 0) {
    return "-";
  }
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return `${hours}h ${minutes}m ${seconds}s`;
  }
  if (minutes > 0) {
    return `${minutes}m ${seconds}s`;
  }
  return `${seconds}s`;
}

export function formatBytes(value: string | number | undefined | null): string {
  if (value === undefined || value === null || value === "") {
    return "-";
  }
  const raw = typeof value === "string" ? value.trim() : String(value);
  if (!/^\d+$/u.test(raw)) {
    return "-";
  }
  const units = ["B", "KB", "MB", "GB", "TB"];
  let unit = 0;
  let threshold = 1024n;
  const bytes = BigInt(raw);
  while (bytes >= threshold && unit < units.length - 1) {
    unit += 1;
    threshold *= 1024n;
  }
  if (unit === 0) {
    return `${bytes.toString()} ${units[0]}`;
  }
  const denominator = 1024n ** BigInt(unit);
  let whole = bytes / denominator;
  const remainder = bytes % denominator;
  let tenth = (remainder * 10n + denominator / 2n) / denominator;
  if (tenth === 10n) {
    whole += 1n;
    tenth = 0n;
  }
  return `${whole.toString()}.${tenth.toString()} ${units[unit]}`;
}

export function formatPercentRate(value: string | number | undefined | null): string {
  if (value === undefined || value === null || value === "") {
    return "-";
  }
  const number = Number(value);
  if (!Number.isFinite(number)) {
    return String(value);
  }
  // Packet loss rate is expressed as a decimal fraction (0.0123 = 1.23%).
  return `${(number * 100).toFixed(2)}%`;
}

export function toLocalIsoDate(value: Date): string {
  const pad = (part: number): string => String(part).padStart(2, "0");
  return `${value.getFullYear()}-${pad(value.getMonth() + 1)}-${pad(value.getDate())}T${pad(value.getHours())}:${pad(value.getMinutes())}:${pad(value.getSeconds())}`;
}

export function exportRowsToCsv(fileName: string, headers: string[], rows: string[][]): void {
  const escapeCsvField = (field: string): string => {
    if (field.includes(",") || field.includes('"') || field.includes("\n")) {
      return `"${field.replace(/"/g, '""')}"`;
    }
    return field;
  };
  const csv = [headers, ...rows]
    .map((row) => row.map(escapeCsvField).join(","))
    .join("\n");
  const blob = new Blob(["\uFEFF" + csv], { type: "text/csv;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  anchor.click();
  URL.revokeObjectURL(url);
}

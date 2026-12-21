/** Line counts offered for a log tail (the backend reads at most 2000). */
export const LOG_LINE_OPTIONS = [100, 200, 500, 1000, 2000];

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

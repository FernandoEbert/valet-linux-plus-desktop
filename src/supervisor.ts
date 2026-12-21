import type { JobState, SupervisorJob } from "./types/valet";

/** Same rule the backend enforces: never starts with `-`, so it can't be read as an option. */
export const JOB_NAME_RE = /^[A-Za-z0-9_][A-Za-z0-9_-]{0,63}$/;
export const MAX_NUMPROCS = 50;
/** First valet-linux-plus with `supervisor:logs --clear`. */
export const LOG_CLEAR_MIN_VALET = "2.8.0";

/** Whether the installed valet can clear a job log; false when its version is unknown. */
export function supportsLogClear(valetVersion: string | null | undefined): boolean {
  const parse = (v: string) => v.split(".").map((part) => Number.parseInt(part, 10) || 0);
  const installed = valetVersion?.match(/\d+(?:\.\d+)*/)?.[0];
  if (!installed) return false;
  const [have, need] = [parse(installed), parse(LOG_CLEAR_MIN_VALET)];
  for (let i = 0; i < need.length; i++) {
    if ((have[i] ?? 0) !== need[i]) return (have[i] ?? 0) > need[i];
  }
  return true;
}

/** Common long-running commands of a Laravel project. */
export const COMMAND_PRESETS: { label: string; command: string }[] = [
  { label: "Horizon", command: "php artisan horizon" },
  { label: "Queue worker", command: "php artisan queue:work --tries=3" },
  { label: "Queue listener (reloads the code)", command: "php artisan queue:listen" },
  { label: "Scheduler", command: "php artisan schedule:work" },
  { label: "Reverb", command: "php artisan reverb:start" },
  { label: "Vite dev server", command: "npm run dev" },
];

/** "RUNNING 2/5" while any process runs, else the state of the job. */
export function statusLabel(job: SupervisorJob): string {
  return job.state === "RUNNING" || job.state === "PARTIAL" ? `RUNNING ${job.running}/${job.numprocs}` : job.state;
}

const STATE_CLASS: Record<JobState, string> = {
  RUNNING: "bg-emerald-50 text-emerald-700 ring-emerald-200 dark:bg-emerald-950/40 dark:text-emerald-300 dark:ring-emerald-900",
  PARTIAL: "bg-amber-50 text-amber-800 ring-amber-200 dark:bg-amber-950/40 dark:text-amber-300 dark:ring-amber-900",
  STARTING: "bg-amber-50 text-amber-800 ring-amber-200 dark:bg-amber-950/40 dark:text-amber-300 dark:ring-amber-900",
  BACKOFF: "bg-amber-50 text-amber-800 ring-amber-200 dark:bg-amber-950/40 dark:text-amber-300 dark:ring-amber-900",
  STOPPING: "bg-amber-50 text-amber-800 ring-amber-200 dark:bg-amber-950/40 dark:text-amber-300 dark:ring-amber-900",
  FATAL: "bg-red-50 text-red-700 ring-red-200 dark:bg-red-950/40 dark:text-red-300 dark:ring-red-900",
  STOPPED: "bg-red-50 text-red-700 ring-red-200 dark:bg-red-950/40 dark:text-red-300 dark:ring-red-900",
  UNKNOWN: "bg-zinc-100 text-zinc-700 ring-zinc-200 dark:bg-zinc-800 dark:text-zinc-300 dark:ring-zinc-700",
};

/** Badge colours of a job state; unknown states (a newer CLI) look like UNKNOWN. */
export function statusClass(state: string): string {
  return STATE_CLASS[state as JobState] ?? STATE_CLASS.UNKNOWN;
}

export function jobsOfSite(jobs: SupervisorJob[], site: string): SupervisorJob[] {
  return jobs.filter((job) => job.site === site);
}

/** The PHP option only replaces a leading `php`. */
export function startsWithPhp(command: string): boolean {
  return /^php(\s|$)/.test(command.trim());
}

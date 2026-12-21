// Mirror of src-tauri/src/valet/model.rs (valet state schema v1 + app fields).

export type Source = "cli" | "files";
export type SiteType = "parked" | "linked" | "proxy" | "other";

export interface CliPhp {
  path: string | null;
  binary: string | null;
  version: string | null;
}

export interface PhpInfo {
  global: string | null;
  cli: CliPhp;
  fallback_binary: string | null;
  installed: string[];
}

export interface Site {
  name: string;
  domain: string;
  url: string;
  path: string | null;
  type: SiteType;
  secure: boolean;
  php: string | null;
  isolated_php: string | null;
  phprc_php: string | null;
  custom_nginx: boolean;
  proxy_host: string | null;
  /** Driver in use: the pinned one, or the detected one. null for proxies and valet < 2.6. */
  driver: string | null;
  /** Driver pinned with `valet driver`; it may no longer exist. */
  pinned_driver: string | null;
}

/** Identified like the CLI queues it: `LaravelValetDriver`, `Specific\WordPressValetDriver`. */
export interface Driver {
  id: string;
  name: string;
  /** Lives in ~/.config/valet/Drivers */
  custom: boolean;
}

export interface Service {
  name: string;
  unit: string;
  /** true running, false stopped/failed, null not installed */
  active: boolean | null;
}

export interface ValetState {
  schema_version: number;
  valet_version: string | null;
  home: string;
  domain: string;
  port: string;
  https_port: string;
  php: PhpInfo;
  paths: string[];
  sites: Site[];
  services: Service[];
  /** null when the CLI has no `valet driver` (valet < 2.6 or the files fallback). */
  drivers: Driver[] | null;
  /** null when the CLI has no Supervisor jobs (valet < 2.7 or the files fallback). */
  supervisor: SupervisorSummary | null;
  source: Source;
  valet_path: string | null;
  warnings: string[];
}

// Supervisor jobs (src-tauri/src/valet/model.rs and supervisor.rs, valet >= 2.7)

/** RUNNING: every process runs; PARTIAL: some do; UNKNOWN: Supervisor is not running. */
export type JobState = "RUNNING" | "PARTIAL" | "STARTING" | "BACKOFF" | "FATAL" | "STOPPING" | "STOPPED" | "UNKNOWN";

export interface SupervisorProcess {
  name: string;
  state: string;
  pid: number | null;
  uptime: string | null;
  description: string;
}

export interface SupervisorJob {
  name: string;
  /** The site that contains `directory`. */
  site: string | null;
  directory: string;
  command: string;
  /** "auto" (the PHP of the project), a version such as "8.3", or null to leave the command as is. */
  php: string | null;
  /** PHP version the command runs with; null when it doesn't start with `php`. */
  php_resolved: string | null;
  numprocs: number;
  autostart: boolean;
  autorestart: boolean;
  extra: string;
  created_at: string | null;
  /** Processes in the RUNNING state. */
  running: number;
  state: JobState;
  /** Log file name in ~/.config/valet/Log. */
  log: string;
  /** Only `get_supervisor` reports them; null in the state. */
  processes: SupervisorProcess[] | null;
}

export interface SupervisorSummary {
  /** Supervisor was selected in `valet install`. */
  enabled: boolean;
  /** The daemon answers; null when not enabled or its jobs couldn't be read. */
  active: boolean | null;
  jobs: SupervisorJob[];
}

/** `valet supervisor --json`: the jobs with their processes. */
export interface SupervisorReport {
  active: boolean;
  jobs: SupervisorJob[];
}

/** A job as the forms edit it. */
export interface SupervisorJobInput {
  directory: string;
  command: string;
  php: string | null;
  numprocs: number;
  autostart: boolean;
  autorestart: boolean;
  extra: string;
}

/** What `--dry-run` prints, with the name the CLI picked. */
export interface SupervisorPreview {
  name: string | null;
  config: string;
}

// Actions (src-tauri/src/valet/actions.rs): a closed set, validated again in Rust.

export type ValetService = "nginx" | "php" | "dnsmasq" | "mysql" | "redis" | "mailpit" | "supervisor";

export type Action =
  | { kind: "start" | "stop" | "restart"; service: ValetService | null }
  | { kind: "park" | "forget"; path: string }
  | { kind: "link"; path: string; name: string }
  | { kind: "unlink"; name: string }
  | { kind: "secure" | "unsecure" | "unisolate"; site: string }
  | { kind: "isolate"; site: string; php: string }
  /** `driver: null` goes back to the automatic detection. */
  | { kind: "driver"; site: string; driver: string | null }
  | { kind: "use"; php: string; update_cli: boolean }
  /** Only the CLI `php` (update-alternatives), without touching the version Valet serves. */
  | { kind: "use_cli"; php: string }
  /** `name: null` lets the CLI name the job after the site and the command. */
  | { kind: "supervisor_new"; name: string | null; job: SupervisorJobInput }
  | { kind: "supervisor_edit"; name: string; job: SupervisorJobInput }
  | { kind: "supervisor_remove"; name: string }
  /** `name: null` acts on every job. */
  | { kind: "supervisor_start" | "supervisor_stop" | "supervisor_restart"; name: string | null }
  | { kind: "supervisor_rebuild" }
  /** Empties the log of a job (valet-linux-plus >= 2.8.0). */
  | { kind: "supervisor_clear_log"; name: string };

export interface ActionResult {
  success: boolean;
  code: number | null;
  command: string;
  privileged: boolean;
  stdout: string;
  stderr: string;
}

// Logs (src-tauri/src/valet/logs.rs)

export interface LogFile {
  name: string;
  size: number;
  /** Unix seconds */
  modified: number | null;
}

export interface LogTail {
  name: string;
  size: number;
  lines: string[];
  truncated: boolean;
}

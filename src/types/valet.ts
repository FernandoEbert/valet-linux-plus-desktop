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
  source: Source;
  valet_path: string | null;
  warnings: string[];
}

// Actions (src-tauri/src/valet/actions.rs): a closed set, validated again in Rust.

export type ValetService = "nginx" | "php" | "dnsmasq" | "mysql" | "redis" | "mailpit";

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
  | { kind: "use_cli"; php: string };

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

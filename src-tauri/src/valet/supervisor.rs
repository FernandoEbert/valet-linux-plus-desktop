//! Supervisor jobs (valet-linux-plus >= 2.7.0).
//!
//! Reads `valet supervisor --json`, builds the arguments shared by the job actions and the
//! `--dry-run` preview, and tells which `valet install` enables Supervisor. Reads run outside the
//! action lock: they don't write anything and must not wait for a long `supervisor:restart`.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::actions::{ActionError, existing_dir, invalid, php_version, strip_ansi, with_no_interaction};
use super::cli::{first_line, json_body};
use super::env::HostEnv;
use super::locate::locate_valet;
use super::model::SupervisorReport;
use super::runner::{CommandOutput, HostRunner, NativeRunner};

/// Stricter than the CLI: a name never starts with `-`, so it can't be read as an option.
static JOB_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_-]{0,63}$").expect("valid regex"));
/// Section header of the rendered config: `[program:shop-horizon]`.
static PROGRAM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\[program:([^\]]+)\]").expect("valid regex"));
/// `ERROR`/`WARN` label of the CLI's console components.
static LABEL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:ERROR|WARN|INFO)\s+").expect("valid regex"));
static SERVICE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]+$").expect("valid regex"));

pub const MAX_NUMPROCS: u32 = 50;

/// Optional services of installs predating the `services` key (`Services::LEGACY_DEFAULT`).
const LEGACY_SERVICES: [&str; 4] = ["mailpit", "mysql", "redis", "ngrok"];

/// A job as the forms edit it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupervisorJobInput {
    pub directory: String,
    pub command: String,
    /// `auto` (the PHP of the project), a version such as `8.3`, or `None` to leave the command as is.
    pub php: Option<String>,
    pub numprocs: u32,
    pub autostart: bool,
    pub autorestart: bool,
    /// Additional Supervisor config, as `key=value` lines.
    #[serde(default)]
    pub extra: String,
}

#[derive(Debug, Clone, Copy)]
pub enum JobTarget<'a> {
    /// `None` lets the CLI name the job after the site and the command.
    New {
        name: Option<&'a str>,
    },
    Edit {
        name: &'a str,
    },
}

/// What `--dry-run` prints, with the name the CLI picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupervisorPreview {
    pub name: Option<String>,
    pub config: String,
}

#[derive(Debug, Error)]
pub enum SupervisorError {
    #[error("valet binary not found in PATH or Composer bin-dir")]
    ValetNotFound,

    #[error("could not run valet: {0}")]
    Spawn(#[from] std::io::Error),

    /// The CLI's own message, e.g. "Supervisor is not enabled…".
    #[error("{0}")]
    Cli(String),

    #[error("invalid output of `valet supervisor --json`: {0}")]
    InvalidJson(#[from] serde_json::Error),

    #[error(transparent)]
    Invalid(#[from] ActionError),
}

pub fn job_name(value: &str) -> Result<String, ActionError> {
    if JOB_NAME_RE.is_match(value) {
        Ok(value.to_owned())
    } else {
        Err(invalid("name", format!("'{value}' is not a job name (letters, numbers, _ and -)")))
    }
}

/// `supervisor:new` / `supervisor:edit` arguments. The edit sends every field, so it never stops at
/// "Nothing to change" and saving an unchanged job restarts nothing (the CLI only reloads changed
/// configs). The command goes after `--` as one argument, which the CLI takes as is.
pub fn job_args(target: JobTarget<'_>, job: &SupervisorJobInput, dry_run: bool) -> Result<Vec<String>, ActionError> {
    let edit = matches!(target, JobTarget::Edit { .. });
    let mut args = match target {
        JobTarget::New { name } => {
            let mut args = vec!["supervisor:new".to_owned()];
            if let Some(name) = name {
                args.push(format!("--name={}", job_name(name)?));
            }
            args
        }
        JobTarget::Edit { name } => vec!["supervisor:edit".to_owned(), job_name(name)?],
    };

    args.push(format!("--dir={}", existing_dir(&job.directory)?));
    args.push(format!("--php={}", php_option(job.php.as_deref())?));
    args.push(format!("--numprocs={}", numprocs(job.numprocs)?));
    if edit || !job.autostart {
        args.push(if job.autostart { "--autostart" } else { "--no-autostart" }.to_owned());
    }
    if edit || !job.autorestart {
        args.push(if job.autorestart { "--autorestart" } else { "--no-autorestart" }.to_owned());
    }
    if job.extra.contains('\0') {
        return Err(invalid("extra", "the additional config contains a NUL byte"));
    }
    if edit || !job.extra.trim().is_empty() {
        args.push(format!("--extra={}", job.extra));
    }
    if dry_run {
        args.push("--dry-run".to_owned());
    }
    args.push("--".to_owned());
    args.push(command(&job.command)?);
    Ok(args)
}

/// `supervisor:start|stop|restart`: one job, or every job.
pub fn control_args(command: &str, name: Option<&str>) -> Result<Vec<String>, ActionError> {
    let target = match name {
        Some(name) => job_name(name)?,
        None => "--all".to_owned(),
    };
    Ok(vec![command.to_owned(), target])
}

fn php_option(php: Option<&str>) -> Result<String, ActionError> {
    match php {
        None => Ok("none".to_owned()),
        Some("auto") => Ok("auto".to_owned()),
        Some(version) => php_version(version),
    }
}

fn numprocs(value: u32) -> Result<u32, ActionError> {
    if (1..=MAX_NUMPROCS).contains(&value) {
        Ok(value)
    } else {
        Err(invalid("numprocs", format!("{value} is not between 1 and {MAX_NUMPROCS}")))
    }
}

fn command(value: &str) -> Result<String, ActionError> {
    let command = value.trim();
    if command.is_empty() || command.contains(['\r', '\n', '\0']) {
        return Err(invalid("command", "the command must be a single, non-empty line"));
    }
    Ok(command.to_owned())
}

/// `valet supervisor --json`: every job with its processes.
pub fn report(runner: &dyn HostRunner, valet: &Path) -> Result<SupervisorReport, SupervisorError> {
    let out = runner.run(&valet.to_string_lossy(), &["supervisor", "--json"])?;
    if !out.success() {
        return Err(cli_error(&out));
    }
    Ok(serde_json::from_str(json_body(&out.stdout))?)
}

/// The config a job would get, without saving it (`--dry-run`); the CLI validates it as on save.
pub fn preview(
    runner: &dyn HostRunner,
    valet: &Path,
    target: JobTarget<'_>,
    job: &SupervisorJobInput,
) -> Result<SupervisorPreview, SupervisorError> {
    let mut args = job_args(target, job, true)?;
    with_no_interaction(&mut args);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();

    let out = runner.run(&valet.to_string_lossy(), &argv)?;
    if !out.success() {
        return Err(cli_error(&out));
    }
    let config = out.stdout.trim().to_owned();
    let name = PROGRAM_RE.captures(&config).map(|c| c[1].to_owned());
    Ok(SupervisorPreview { name, config })
}

/// The first line the CLI printed, without its console label.
fn cli_error(out: &CommandOutput) -> SupervisorError {
    let message = first_line(&strip_ansi(&out.stderr))
        .or_else(|| first_line(&strip_ansi(&out.stdout)))
        .map(|line| LABEL_RE.replace(&line, "").into_owned())
        .unwrap_or_else(|| format!("valet exited with code {:?}", out.code));
    SupervisorError::Cli(message)
}

/// `valet install` with the optional services already enabled plus Supervisor. Only the
/// `services` key of config.json is read. `None` when the file can't be read.
pub fn install_command(env: &HostEnv) -> Option<String> {
    let text = std::fs::read_to_string(env.valet_home().join("config.json")).ok()?;
    let config: serde_json::Value = serde_json::from_str(&text).ok()?;

    let mut services: Vec<String> = match config.get("services") {
        Some(serde_json::Value::Array(list)) => list
            .iter()
            .filter_map(serde_json::Value::as_str)
            .filter(|service| SERVICE_RE.is_match(service))
            .map(str::to_owned)
            .collect(),
        _ => LEGACY_SERVICES.iter().map(|&s| s.to_owned()).collect(),
    };
    if !services.iter().any(|s| s == "supervisor") {
        services.push("supervisor".to_owned());
    }
    Some(format!("valet install --services={}", services.join(",")))
}

fn locate(runner: &dyn HostRunner, env: &HostEnv) -> Result<std::path::PathBuf, SupervisorError> {
    locate_valet(runner, env).ok_or(SupervisorError::ValetNotFound)
}

#[tauri::command]
pub async fn get_supervisor() -> Result<SupervisorReport, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let runner = NativeRunner::default();
        let env = HostEnv::from_process();
        report(&runner, &locate(&runner, &env)?)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e: SupervisorError| e.to_string())
}

/// `name`: the job being edited (`edit`), or the name typed for a new job.
#[tauri::command]
pub async fn preview_supervisor_job(
    job: SupervisorJobInput,
    name: Option<String>,
    edit: bool,
) -> Result<SupervisorPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let target = match (edit, name.as_deref()) {
            (true, Some(name)) => JobTarget::Edit { name },
            (true, None) => return Err(SupervisorError::Invalid(invalid("name", "the job to edit is missing"))),
            (false, name) => JobTarget::New { name },
        };
        let runner = NativeRunner::default();
        let env = HostEnv::from_process();
        preview(&runner, &locate(&runner, &env)?, target, &job)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn supervisor_install_command() -> Option<String> {
    install_command(&HostEnv::from_process())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valet::model::JobState;
    use crate::valet::runner::fake::FakeRunner;
    use std::fs;

    const REPORT: &str = include_str!("../../tests/fixtures/supervisor.json");
    const DRY_RUN: &str = include_str!("../../tests/fixtures/supervisor_dry_run.conf");

    fn job(directory: &Path) -> SupervisorJobInput {
        SupervisorJobInput {
            directory: directory.to_string_lossy().into_owned(),
            command: "php artisan horizon".to_owned(),
            php: Some("auto".to_owned()),
            numprocs: 1,
            autostart: true,
            autorestart: true,
            extra: String::new(),
        }
    }

    fn env(home: &Path) -> HostEnv {
        HostEnv {
            home: home.to_path_buf(),
            path: None,
            usr_bin: home.join("usr/bin"),
            force_files: false,
            helper: home.join("helper"),
        }
    }

    #[test]
    fn builds_the_arguments_of_a_new_job() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_string_lossy().into_owned();

        assert_eq!(
            job_args(JobTarget::New { name: None }, &job(tmp.path()), false).unwrap(),
            ["supervisor:new", &format!("--dir={dir}"), "--php=auto", "--numprocs=1", "--", "php artisan horizon"]
        );

        let custom = SupervisorJobInput {
            command: "  php artisan queue:work --tries=3  ".to_owned(),
            php: Some("8.2".to_owned()),
            numprocs: 5,
            autostart: false,
            autorestart: false,
            extra: "stopwaitsecs=3600\nenvironment=APP_ENV=\"local\"".to_owned(),
            ..job(tmp.path())
        };
        assert_eq!(
            job_args(JobTarget::New { name: Some("shop-queue") }, &custom, true).unwrap(),
            [
                "supervisor:new",
                "--name=shop-queue",
                &format!("--dir={dir}"),
                "--php=8.2",
                "--numprocs=5",
                "--no-autostart",
                "--no-autorestart",
                "--extra=stopwaitsecs=3600\nenvironment=APP_ENV=\"local\"",
                "--dry-run",
                "--",
                "php artisan queue:work --tries=3",
            ]
        );
    }

    #[test]
    fn an_edit_sends_every_field() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_string_lossy().into_owned();
        let none = SupervisorJobInput { php: None, ..job(tmp.path()) };

        assert_eq!(
            job_args(JobTarget::Edit { name: "shop-horizon" }, &none, false).unwrap(),
            [
                "supervisor:edit",
                "shop-horizon",
                &format!("--dir={dir}"),
                "--php=none",
                "--numprocs=1",
                "--autostart",
                "--autorestart",
                "--extra=",
                "--",
                "php artisan horizon",
            ]
        );
    }

    #[test]
    fn rejects_unsafe_jobs() {
        let tmp = tempfile::tempdir().unwrap();
        let base = job(tmp.path());
        let new = |name| JobTarget::New { name: Some(name) };

        for name in ["--help", "-x", "my job", "a/b", "", &"a".repeat(65)] {
            assert!(job_args(new(name), &base, false).is_err(), "name {name:?}");
        }
        assert!(job_args(JobTarget::Edit { name: "--all" }, &base, false).is_err());

        let invalid_jobs = [
            SupervisorJobInput { directory: "relative/dir".to_owned(), ..base.clone() },
            SupervisorJobInput { directory: tmp.path().join("missing").to_string_lossy().into_owned(), ..base.clone() },
            SupervisorJobInput { command: "   ".to_owned(), ..base.clone() },
            SupervisorJobInput { command: "php artisan horizon\nuser=root".to_owned(), ..base.clone() },
            SupervisorJobInput { command: "php\0".to_owned(), ..base.clone() },
            SupervisorJobInput { php: Some("latest".to_owned()), ..base.clone() },
            SupervisorJobInput { numprocs: 0, ..base.clone() },
            SupervisorJobInput { numprocs: 51, ..base.clone() },
            SupervisorJobInput { extra: "a=b\0".to_owned(), ..base.clone() },
        ];
        for job in invalid_jobs {
            assert!(job_args(JobTarget::New { name: None }, &job, false).is_err(), "{job:?}");
        }
    }

    #[test]
    fn controls_one_job_or_every_job() {
        assert_eq!(
            control_args("supervisor:restart", Some("shop-horizon")).unwrap(),
            ["supervisor:restart", "shop-horizon"]
        );
        assert_eq!(control_args("supervisor:stop", None).unwrap(), ["supervisor:stop", "--all"]);
        assert!(control_args("supervisor:start", Some("--all")).is_err());
    }

    #[test]
    fn reads_the_jobs_with_their_processes() {
        let runner = FakeRunner::new().ok("/bin/valet supervisor --json", &format!("PHP Deprecated: noise\n{REPORT}"));

        let report = report(&runner, Path::new("/bin/valet")).unwrap();

        assert!(report.active);
        let states: Vec<JobState> = report.jobs.iter().map(|j| j.state).collect();
        assert_eq!(states, [JobState::Running, JobState::Partial, JobState::Fatal]);
        let queue = &report.jobs[1];
        assert_eq!((queue.running, queue.numprocs), (2, 5));
        assert_eq!(queue.processes.as_ref().unwrap().len(), 5);
        assert_eq!(queue.processes.as_ref().unwrap()[0].pid, Some(1701));
        assert_eq!(report.jobs[2].site, None);
    }

    #[test]
    fn reports_the_cli_message_when_supervisor_is_not_enabled() {
        let runner = FakeRunner::new().respond(
            "/bin/valet supervisor --json",
            1,
            "\n   \x1b[41m ERROR \x1b[0m  Supervisor is not enabled. Run `valet install` and select it.\n",
        );

        let err = report(&runner, Path::new("/bin/valet")).unwrap_err();
        assert_eq!(err.to_string(), "Supervisor is not enabled. Run `valet install` and select it.");
    }

    #[test]
    fn previews_a_job_and_the_name_the_cli_picked() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_string_lossy().into_owned();
        let line = format!(
            "/bin/valet supervisor:new --dir={dir} --php=auto --numprocs=1 --dry-run --no-interaction -- php artisan horizon"
        );
        let runner = FakeRunner::new().ok(&line, DRY_RUN);

        let preview =
            preview(&runner, Path::new("/bin/valet"), JobTarget::New { name: None }, &job(tmp.path())).unwrap();

        assert_eq!(preview.name.as_deref(), Some("shop-horizon"));
        assert!(preview.config.starts_with("; Managed by Valet Linux+"));
    }

    #[test]
    fn a_preview_returns_the_validation_error_of_the_cli() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_string_lossy().into_owned();
        let php82 = SupervisorJobInput { php: Some("8.2".to_owned()), ..job(tmp.path()) };
        let line = format!(
            "/bin/valet supervisor:new --dir={dir} --php=8.2 --numprocs=1 --dry-run --no-interaction -- php artisan horizon"
        );
        let runner =
            FakeRunner::new().respond(&line, 1, "\n   ERROR  PHP 8.2 is not installed: no php8.2 binary was found.\n");

        let err = preview(&runner, Path::new("/bin/valet"), JobTarget::New { name: None }, &php82).unwrap_err();
        assert_eq!(err.to_string(), "PHP 8.2 is not installed: no php8.2 binary was found.");
    }

    #[test]
    fn builds_the_install_command_from_the_enabled_services() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join(".config/valet/config.json");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        let env = env(tmp.path());

        fs::write(
            &config,
            r#"{"services": ["mailpit", "mariadb", "redis", "ngrok"], "mysql": {"password": "secret"}}"#,
        )
        .unwrap();
        assert_eq!(
            install_command(&env).as_deref(),
            Some("valet install --services=mailpit,mariadb,redis,ngrok,supervisor")
        );

        fs::write(&config, r#"{"services": ["redis", "supervisor", "bad;rm -rf"]}"#).unwrap();
        assert_eq!(install_command(&env).as_deref(), Some("valet install --services=redis,supervisor"));

        fs::write(&config, r#"{"services": []}"#).unwrap();
        assert_eq!(install_command(&env).as_deref(), Some("valet install --services=supervisor"));

        fs::write(&config, r#"{"domain": "test"}"#).unwrap();
        assert_eq!(
            install_command(&env).as_deref(),
            Some("valet install --services=mailpit,mysql,redis,ngrok,supervisor"),
            "installs predating the services option"
        );

        fs::write(&config, "{").unwrap();
        assert_eq!(install_command(&env), None);
    }
}

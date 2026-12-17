//! Background state monitor: reads the Valet state right away on a trigger (the inotify watcher
//! on `~/.config/valet` and the parked paths, the UI or the tray), pushes it to the UI, updates
//! the tray and notifies when a running service stops.
//!
//! The periodic read is only a fallback in case a file event is missed (or a service stops,
//! which changes no file): every 3 min while the window is visible and every 10 min while
//! hidden. Every read runs `valet`, so polling more often only costs CPU and disk I/O. The one
//! exception is a Supervisor job that is starting or stopping: it reaches its final state (e.g.
//! FATAL) within seconds, so the state is read again every 5 s, a bounded number of times.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use super::{Shared, tray, window};
use crate::valet::model::{JobState, Service, SupervisorJob, ValetState};
use crate::valet::state::load_host_state;

pub const VISIBLE_INTERVAL: Duration = Duration::from_secs(3 * 60);
pub const HIDDEN_INTERVAL: Duration = Duration::from_secs(10 * 60);
/// While a Supervisor job is starting or stopping.
pub const SETTLE_INTERVAL: Duration = Duration::from_secs(5);
/// A job settles within a minute (`stopwaitsecs` is 60 s); never poll fast for longer.
pub const SETTLE_READS: u32 = 12;

/// Event with the full state after every read.
pub const STATE_EVENT: &str = "valet://state";
/// Event with the error message when a read fails.
pub const STATE_ERROR_EVENT: &str = "valet://state-error";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// `~/.config/valet` or a parked path changed.
    FilesChanged,
    /// The UI or the tray asked for a fresh read.
    Refresh,
    /// A Supervisor job is starting or stopping: read again soon (no immediate read).
    Settle,
}

/// Services that were running in `prev` and are stopped in `next`. Nothing on the first read,
/// and services that are not installed (`None`) never count.
pub fn stopped_services<'a>(prev: Option<&ValetState>, next: &'a ValetState) -> Vec<&'a Service> {
    let Some(prev) = prev else { return Vec::new() };
    next.services
        .iter()
        .filter(|s| s.active == Some(false))
        .filter(|s| prev.services.iter().any(|p| p.name == s.name && p.active == Some(true)))
        .collect()
}

/// Supervisor jobs in FATAL in `next` that were not in `prev` (new jobs included). Nothing on the
/// first read, nor when `prev` had no Supervisor section (e.g. back from the files fallback).
pub fn fatal_jobs<'a>(prev: Option<&ValetState>, next: &'a ValetState) -> Vec<&'a SupervisorJob> {
    let Some(before) = prev.and_then(|p| p.supervisor.as_ref()) else { return Vec::new() };
    let Some(now) = next.supervisor.as_ref() else { return Vec::new() };
    now.jobs
        .iter()
        .filter(|job| job.state == JobState::Fatal)
        .filter(|job| !before.jobs.iter().any(|b| b.name == job.name && b.state == JobState::Fatal))
        .collect()
}

/// Some Supervisor job is starting or stopping, so its final state is seconds away.
pub fn settling(state: &ValetState) -> bool {
    state.supervisor.as_ref().is_some_and(|s| {
        s.jobs.iter().any(|job| matches!(job.state, JobState::Starting | JobState::Backoff | JobState::Stopping))
    })
}

pub fn next_interval(visible: bool, settle: bool) -> Duration {
    match (settle, visible) {
        (true, _) => SETTLE_INTERVAL,
        (false, true) => VISIBLE_INTERVAL,
        (false, false) => HIDDEN_INTERVAL,
    }
}

pub fn spawn(app: AppHandle, triggers: Receiver<Trigger>) {
    std::thread::Builder::new()
        .name("valet-monitor".into())
        .spawn(move || {
            // Consecutive fast reads, reset once no job is settling.
            let mut settle_reads = 0;
            loop {
                let state = refresh(&app);
                let mut settle = state.as_ref().is_some_and(settling) && settle_reads < SETTLE_READS;
                settle_reads = if state.as_ref().is_some_and(settling) { settle_reads + 1 } else { 0 };
                loop {
                    match triggers.recv_timeout(next_interval(window::is_visible(&app), settle)) {
                        // A read made elsewhere (the UI) saw a job settling: keep waiting, but less.
                        Ok(Trigger::Settle) => {
                            settle = settle || settle_reads < SETTLE_READS;
                            continue;
                        }
                        Ok(_) | Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                // Coalesce a burst of triggers into a single read.
                while triggers.try_recv().is_ok() {}
            }
        })
        .expect("spawn monitor thread");
}

/// Reads the state and publishes it (blocking).
pub fn refresh(app: &AppHandle) -> Option<ValetState> {
    match load_host_state() {
        Ok(state) => {
            observe(app, &state);
            Some(state)
        }
        Err(err) => {
            let _ = app.emit(STATE_ERROR_EVENT, err.to_string());
            None
        }
    }
}

/// Publishes a fresh state: UI event, tray, watcher paths and service-down / job-failed
/// notifications.
pub fn observe(app: &AppHandle, state: &ValetState) {
    let shared = app.state::<Shared>();
    let (changed, stopped, failed): (bool, Vec<String>, Vec<String>) = {
        let mut last = shared.last_state.lock().unwrap_or_else(|p| p.into_inner());
        let changed = last.as_ref() != Some(state);
        let stopped = stopped_services(last.as_ref(), state).into_iter().map(|s| s.name.clone()).collect();
        let failed = fatal_jobs(last.as_ref(), state).into_iter().map(|j| j.name.clone()).collect();
        *last = Some(state.clone());
        (changed, stopped, failed)
    };

    if settling(state) {
        shared.trigger(Trigger::Settle);
    }

    let _ = app.emit(STATE_EVENT, state);

    if changed {
        tray::update(app, state);
        shared.sync_watcher(state);
    }

    if !stopped.is_empty() && shared.settings().notify_service_down {
        notify(app, "Valet service down", &format!("{} stopped.", stopped.join(", ")));
    }

    if !failed.is_empty() && shared.settings().notify_job_failed {
        notify(app, "Supervisor job failed", &format!("{} keeps exiting (FATAL). Check its log.", failed.join(", ")));
    }
}

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(services: &[(&str, Option<bool>)]) -> ValetState {
        let mut state: ValetState =
            serde_json::from_str(include_str!("../../tests/fixtures/state_v1.json")).expect("fixture");
        state.services = services
            .iter()
            .map(|(name, active)| Service { name: (*name).into(), unit: (*name).into(), active: *active })
            .collect();
        state
    }

    fn names(services: Vec<&Service>) -> Vec<&str> {
        services.into_iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn reports_services_that_went_down() {
        let prev = state(&[("nginx", Some(true)), ("redis", Some(true)), ("mysql", Some(false))]);
        let next = state(&[("nginx", Some(false)), ("redis", Some(true)), ("mysql", Some(false))]);
        assert_eq!(names(stopped_services(Some(&prev), &next)), ["nginx"]);
    }

    #[test]
    fn ignores_first_read_not_installed_and_new_services() {
        let next = state(&[("nginx", Some(false))]);
        assert!(stopped_services(None, &next).is_empty(), "first read");

        let prev = state(&[("redis", None)]);
        let next = state(&[("redis", Some(false)), ("php8.3", Some(false))]);
        assert!(stopped_services(Some(&prev), &next).is_empty(), "was not running / is new");
    }

    fn with_jobs(jobs: &[(&str, JobState)]) -> ValetState {
        let mut state = state(&[]);
        state.supervisor = Some(crate::valet::model::SupervisorSummary {
            enabled: true,
            active: Some(true),
            jobs: jobs
                .iter()
                .map(|(name, job_state)| {
                    serde_json::from_value(serde_json::json!({"name": name, "state": job_state})).expect("job")
                })
                .collect(),
        });
        state
    }

    fn job_names(jobs: Vec<&SupervisorJob>) -> Vec<&str> {
        jobs.into_iter().map(|j| j.name.as_str()).collect()
    }

    #[test]
    fn reports_jobs_that_became_fatal() {
        let prev = with_jobs(&[("a", JobState::Starting), ("b", JobState::Fatal), ("c", JobState::Running)]);
        let next = with_jobs(&[
            ("a", JobState::Fatal),
            ("b", JobState::Fatal),
            ("c", JobState::Running),
            ("new", JobState::Fatal),
        ]);
        assert_eq!(job_names(fatal_jobs(Some(&prev), &next)), ["a", "new"]);
    }

    #[test]
    fn ignores_fatal_jobs_on_the_first_read_or_without_a_previous_supervisor() {
        let next = with_jobs(&[("a", JobState::Fatal)]);
        assert!(fatal_jobs(None, &next).is_empty(), "first read");
        assert!(fatal_jobs(Some(&state(&[])), &next).is_empty(), "previous state had no supervisor section");
    }

    #[test]
    fn polls_fast_only_while_a_job_settles() {
        assert!(settling(&with_jobs(&[("a", JobState::Running), ("b", JobState::Backoff)])));
        assert!(settling(&with_jobs(&[("a", JobState::Stopping)])));
        assert!(!settling(&with_jobs(&[("a", JobState::Running), ("b", JobState::Fatal), ("c", JobState::Stopped)])));
        assert!(!settling(&state(&[])));

        assert_eq!(next_interval(true, true), SETTLE_INTERVAL);
        assert_eq!(next_interval(false, true), SETTLE_INTERVAL);
        assert_eq!(next_interval(true, false), VISIBLE_INTERVAL);
        assert_eq!(next_interval(false, false), HIDDEN_INTERVAL);
    }

    #[test]
    fn ignores_services_that_disappeared() {
        let prev = state(&[("php8.2", Some(true))]);
        let next = state(&[]);
        assert!(stopped_services(Some(&prev), &next).is_empty());
    }
}

use super::executor::{command_args, materialize_execution};
use super::models::{ScheduleMode, ScheduledJob};
use super::paths::{definition_path, ensure_dirs, wrapper_path};
use crate::file_ops::remove_file_if_exists;
use plist::{Dictionary, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

pub fn write_job_files(job: &ScheduledJob) -> Result<(), String> {
    ensure_dirs()?;
    let execution = materialize_execution(job)?;
    let base_args = command_args(job, &execution)?;
    let wrapper_path = write_wrapper_if_needed(job, &base_args)?;
    let program_args = if let Some(wrapper) = &wrapper_path {
        vec![wrapper.display().to_string()]
    } else {
        base_args
    };

    for path in [&job.stdout_path, &job.stderr_path] {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|err| err.to_string())?;
    }

    let path = definition_path(&job.id, &job.label)?;
    let plist = build_plist(job, program_args);
    let mut file = fs::File::create(path).map_err(|err| err.to_string())?;
    Value::Dictionary(plist)
        .to_writer_xml(&mut file)
        .map_err(|err| err.to_string())?;

    Ok(())
}

fn write_wrapper_if_needed(
    job: &ScheduledJob,
    command_args: &[String],
) -> Result<Option<PathBuf>, String> {
    if job.schedule.mode != ScheduleMode::Calendar || job.schedule.calendar.second == 0 {
        return Ok(None);
    }
    let path = wrapper_path(&job.id)?;
    let command = command_args
        .iter()
        .map(|arg| shell_words::quote(arg).into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    let content = wrapper_contents(job.schedule.calendar.second, &command);
    fs::write(&path, content).map_err(|err| err.to_string())?;
    make_executable(&path)?;
    Ok(Some(path))
}

fn wrapper_contents(second: u8, command: &str) -> String {
    format!("#!/bin/sh\nsleep {second}\nexec {command}\n")
}

fn build_plist(job: &ScheduledJob, program_args: Vec<String>) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Label".into(), Value::String(job.label.clone()));
    dict.insert(
        "ProgramArguments".into(),
        Value::Array(program_args.into_iter().map(Value::String).collect()),
    );
    dict.insert("RunAtLoad".into(), Value::Boolean(false));
    dict.insert(
        "StandardOutPath".into(),
        Value::String(job.stdout_path.clone()),
    );
    dict.insert(
        "StandardErrorPath".into(),
        Value::String(job.stderr_path.clone()),
    );

    if !job.execution.working_directory.trim().is_empty() {
        dict.insert(
            "WorkingDirectory".into(),
            Value::String(job.execution.working_directory.trim().to_string()),
        );
    }

    let environment = job
        .execution
        .environment
        .iter()
        .filter(|item| !item.key.trim().is_empty())
        .map(|item| {
            (
                item.key.trim().to_string(),
                Value::String(item.value.clone()),
            )
        })
        .collect::<Dictionary>();
    if !environment.is_empty() {
        dict.insert(
            "EnvironmentVariables".into(),
            Value::Dictionary(environment),
        );
    }

    match job.schedule.mode {
        ScheduleMode::Calendar => {
            let mut schedule = Dictionary::new();
            if let Some(month) = job.schedule.calendar.month {
                schedule.insert("Month".into(), Value::Integer(month.into()));
            }
            if let Some(day) = job.schedule.calendar.day {
                schedule.insert("Day".into(), Value::Integer(day.into()));
            }
            if let Some(hour) = job.schedule.calendar.hour {
                schedule.insert("Hour".into(), Value::Integer(hour.into()));
            }
            if let Some(minute) = job.schedule.calendar.minute {
                schedule.insert("Minute".into(), Value::Integer(minute.into()));
            }
            dict.insert("StartCalendarInterval".into(), Value::Dictionary(schedule));
        }
        ScheduleMode::Interval => {
            dict.insert(
                "StartInterval".into(),
                Value::Integer(job.schedule.interval.seconds.into()),
            );
        }
    }

    dict
}

fn make_executable(path: &PathBuf) -> Result<(), String> {
    let mut permissions = fs::metadata(path)
        .map_err(|err| err.to_string())?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|err| err.to_string())
}

pub fn remove_job_files(job: &ScheduledJob) -> Result<(), String> {
    remove_file_if_exists(&definition_path(&job.id, &job.label)?)?;
    remove_file_if_exists(&wrapper_path(&job.id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::models::{
        CalendarSchedule, EnvironmentVar, ExecutionMode, IntervalSchedule, JobExecution,
        JobSchedule, JobStatus, ScheduleMode, ScheduledJob,
    };

    fn job(mode: ScheduleMode, second: u8, interval: u32) -> ScheduledJob {
        ScheduledJob {
            id: "job-1234567890".to_string(),
            label: "com.gavin.tick.test-job-1234567890".to_string(),
            name: "Test".to_string(),
            description: "".to_string(),
            status: JobStatus::Disabled,
            schedule: JobSchedule {
                mode,
                calendar: CalendarSchedule {
                    month: None,
                    day: None,
                    hour: Some(9),
                    minute: Some(30),
                    second,
                },
                interval: IntervalSchedule { seconds: interval },
            },
            execution: JobExecution {
                mode: ExecutionMode::InlineShell,
                inline_script: "echo ok".to_string(),
                script_path: "".to_string(),
                interpreter: "/bin/sh".to_string(),
                arguments: "".to_string(),
                working_directory: "".to_string(),
                environment: vec![EnvironmentVar {
                    key: "FOO".to_string(),
                    value: "bar".to_string(),
                }],
            },
            stdout_path: "/tmp/tick-test.out.log".to_string(),
            stderr_path: "/tmp/tick-test.err.log".to_string(),
            definition_path: "/tmp/com.gavin.tick.test-job.plist".to_string(),
            last_modified_at: "2026-05-06T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn gui_path_detection_and_launchagent_execution_share_resolved_node() {
        use crate::scheduler::runtime;
        const FIXTURE: &str = "TICK_NODE_DISCOVERY_FIXTURE";
        if let Some(root) = std::env::var_os(FIXTURE) {
            let root = PathBuf::from(root);
            let node = root
                .join("aliases/default/bin/node")
                .canonicalize()
                .unwrap();
            let expected_node = node.to_string_lossy().into_owned();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let status = runtime::detect_default_node_runtime().await;
                assert!(status.available, "{:?}", status.reason);
                assert_eq!(
                    status.executable_path.as_deref(),
                    Some(expected_node.as_str())
                );
                assert_eq!(
                    runtime::default_node_command().await.unwrap(),
                    vec![expected_node.clone()]
                );
            });
            let script = root.join("task with spaces.js");
            fs::write(&script, "console.log('tick-gui-node-ok');").unwrap();
            for interpreter in ["", "node --no-warnings", "/usr/bin/env node --no-warnings"] {
                let mut job = job(ScheduleMode::Interval, 0, 60);
                job.execution.interpreter = interpreter.into();
                runtime
                    .block_on(runtime::ensure_node_runtime_for_execution(&job.execution))
                    .unwrap();
                let args = command_args(
                    &job,
                    &super::super::executor::MaterializedExecution {
                        inline_script_path: Some(script.clone()),
                    },
                )
                .unwrap();
                assert_eq!(args[0], expected_node);
                if !interpreter.is_empty() {
                    assert_eq!(args[1], "--no-warnings");
                }
                let plist = build_plist(&job, args.clone());
                assert_eq!(
                    plist["ProgramArguments"].as_array().unwrap()[0].as_string(),
                    Some(expected_node.as_str())
                );
                let output = std::process::Command::new(&args[0])
                    .args(&args[1..])
                    .output()
                    .unwrap();
                assert!(output.status.success(), "{:?}", output.stderr);
                assert_eq!(
                    String::from_utf8_lossy(&output.stdout).trim(),
                    "tick-gui-node-ok"
                );
            }
            return;
        }
        // Isolate PATH in a subprocess, avoiding process-global environment races.
        let node = super::super::runtime_macos::resolve_command(vec!["node".into()]).unwrap();
        let root = std::env::temp_dir().join(format!("tick gui node {}", uuid::Uuid::new_v4()));
        let bin = root.join("aliases/default/bin");
        fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(&node[0], bin.join("node")).unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "scheduler::plist_writer::tests::gui_path_detection_and_launchagent_execution_share_resolved_node", "--nocapture"])
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("FNM_DIR", &root)
            .env(FIXTURE, &root)
            .output().unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn calendar_schedule_uses_start_calendar_interval() {
        let plist = build_plist(
            &job(ScheduleMode::Calendar, 0, 30),
            vec!["/bin/sh".to_string()],
        );
        assert!(plist.contains_key("StartCalendarInterval"));
        assert!(!plist.contains_key("StartInterval"));
    }

    #[test]
    fn interval_schedule_uses_start_interval() {
        let plist = build_plist(
            &job(ScheduleMode::Interval, 0, 30),
            vec!["/bin/sh".to_string()],
        );
        assert_eq!(plist.get("StartInterval"), Some(&Value::Integer(30.into())));
    }

    #[test]
    fn quotes_calendar_second_wrapper_arguments() {
        let args = ["/bin/sh".to_string(), "/tmp/a b.sh".to_string()];
        let command = args
            .iter()
            .map(|arg| shell_words::quote(arg).into_owned())
            .collect::<Vec<_>>()
            .join(" ");
        let content = wrapper_contents(5, &command);
        assert!(content.contains("sleep 5"));
        assert!(content.contains("'/tmp/a b.sh'"));
    }
}

use crate::support::{project, wait_until};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};

const CHILDREN: &str = "twa-children";

fn start(name: &str, class: &str, options: Value, path: Option<&Path>) -> Child {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children").join(name);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("options.json"), options.to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.args(["check", "--text"]).arg(project()).arg(class).arg(directory.join("model")).arg(directory.join("options.json"));
    if let Some(path) = path {
        command.env("PATH", format!("{}:{}", path.display(), std::env::var("PATH").unwrap()));
    }
    command.stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap()
}

fn children_of(pid: u32, name: &str) -> Option<u32> {
    let output = Command::new("pgrep").args(["-P", &pid.to_string(), name]).output().unwrap();
    String::from_utf8(output.stdout).unwrap().lines().next().map(|line| line.parse().unwrap())
}

fn gone(group: u32) -> Option<()> {
    (unsafe { libc::kill(-i32::try_from(group).unwrap(), 0) } != 0).then_some(())
}

fn signal(tool: &mut Child, signal: i32) -> ExitStatus {
    unsafe { libc::kill(i32::try_from(tool.id()).unwrap(), signal) };
    tool.wait().unwrap()
}

#[test]
fn termination_during_a_model_check_stops_the_checker() {
    use std::os::unix::fs::PermissionsExt;

    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/terminate-bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("everystate"), "#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\nexec sleep 3600\n").unwrap();
    std::fs::set_permissions(bin.join("everystate"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut tool = start("terminate", "App\\MoneyTransferWorkflow", json!({ "arguments": ["A", "B", "ref", 10], "standard": true }), Some(&bin));
    let checker = wait_until(|| children_of(tool.id(), "sleep"));

    let status = signal(&mut tool, libc::SIGTERM);
    wait_until(|| gone(checker));

    assert_eq!(status.code(), Some(143));
}

#[test]
fn second_command_on_a_busy_output_directory_stops_and_works_after_the_first_ends() {
    use std::os::unix::fs::PermissionsExt;

    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/busy-bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("everystate"), "#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\nexec sleep 3600\n").unwrap();
    std::fs::set_permissions(bin.join("everystate"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let options = json!({ "arguments": ["A", "B", "ref", 10], "standard": true });
    let mut first = start("busy", "App\\MoneyTransferWorkflow", options, Some(&bin));
    wait_until(|| children_of(first.id(), "sleep"));
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/busy");
    let second = || {
        let output = Command::new(env!("CARGO_BIN_EXE_twa"))
            .arg(project())
            .arg("App\\MoneyTransferWorkflow")
            .arg(directory.join("model"))
            .arg(directory.join("options.json"))
            .output()
            .unwrap();
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
    };

    let busy = second();
    signal(&mut first, libc::SIGTERM);
    let free = second();

    let model = directory.join("model");
    assert_eq!(
        (busy, free),
        (
            (
                Some(2),
                String::new(),
                format!(
                    "Another twa command uses the output directory {}. Give each command its own output directory, or wait until that command ends.\n",
                    model.display()
                )
            ),
            (Some(0), format!("{}\n", model.join("MoneyTransferWorkflow.tla").display()), String::new())
        )
    );
}

#[test]
fn output_directory_that_goes_away_during_a_check_is_named() {
    use std::os::unix::fs::PermissionsExt;

    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/away");
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let model = directory.join("model");
    let moves_the_output_directory = format!("#!/bin/sh\nif [ \"$1\" != -version ]; then mv '{0}' '{0}'-$$; fi\n", model.display());
    std::fs::write(directory.join("bin/everystate"), moves_the_output_directory).unwrap();
    std::fs::set_permissions(directory.join("bin/everystate"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(directory.join("options.json"), json!({ "arguments": ["A", "B", "ref", 10], "standard": true }).to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(project())
        .arg("App\\MoneyTransferWorkflow")
        .arg(&model)
        .arg(directory.join("options.json"))
        .env("PATH", format!("{}:{}", directory.join("bin").display(), std::env::var("PATH").unwrap()))
        .output()
        .unwrap();

    let expected = format!("The output directory {} went away while the command ran. Keep the output directory until the command ends.\n", model.display());
    assert_eq!((output.status.code(), String::from_utf8(output.stderr).unwrap()), (Some(2), expected));
}

fn closed_output(command: &mut Command) -> (Child, ExitStatus, String) {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut tool = command.stdout(writer).stderr(Stdio::piped()).spawn().unwrap();
    let mut stderr = String::new();
    std::io::Read::read_to_string(tool.stderr.as_mut().unwrap(), &mut stderr).unwrap();
    let status = tool.wait().unwrap();
    (tool, status, stderr)
}

#[test]
fn closed_output_ends_lint_quietly() {
    let (_, status, stderr) = closed_output(Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(project()).arg("App\\Lint\\SideEffectWorkflow"));

    assert_eq!((status.code(), stderr.as_str()), (Some(141), ""));
}

#[test]
fn closed_output_ends_check_quietly() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/closed");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("options.json"), json!({ "standard": true }).to_string()).unwrap();

    let (_, status, stderr) = closed_output(
        Command::new(env!("CARGO_BIN_EXE_twa"))
            .args(["check", "--text"])
            .arg(project())
            .arg("App\\TimerWorkflow")
            .arg(directory.join("model"))
            .arg(directory.join("options.json")),
    );

    assert_eq!((status.code(), stderr.as_str()), (Some(141), ""));
}

#[test]
fn closed_output_ends_audit_quietly() {
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/closed-audit");

    let (_, status, stderr) = closed_output(Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(project().join("audit")).arg(output));

    assert_eq!((status.code(), stderr.as_str()), (Some(141), ""));
}

fn ended_pid() -> u32 {
    let ended = Command::new("true").spawn().unwrap();
    let pid = ended.id();
    ended.wait_with_output().unwrap();
    pid
}

fn host_directory_of(pid: u32, number: u32) -> PathBuf {
    let directory = std::env::temp_dir().join(CHILDREN).join(format!("host-{pid}-{number}"));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("worker.php"), "<?php\n").unwrap();
    directory
}

fn lint() -> Option<i32> {
    Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(project()).arg("App\\TimerWorkflow").output().unwrap().status.code()
}

#[test]
fn start_removes_the_directory_of_an_ended_run() {
    let abandoned = host_directory_of(ended_pid(), 0);

    assert_eq!((lint(), abandoned.exists()), (Some(0), false));
}

#[test]
fn start_keeps_the_directory_of_a_running_process() {
    let running = host_directory_of(std::process::id(), 0);

    let left = (lint(), running.join("worker.php").exists());
    std::fs::remove_dir_all(&running).unwrap();

    assert_eq!(left, (Some(0), true));
}

#[test]
fn start_keeps_a_link_with_the_name_of_an_ended_run() {
    let link = std::env::temp_dir().join(CHILDREN).join(format!("host-{}-1", ended_pid()));
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/children/linked");
    for directory in [link.parent().unwrap(), &target] {
        std::fs::create_dir_all(directory).unwrap();
    }
    std::fs::write(target.join("worker.php"), "<?php\n").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let left = (lint(), link.is_symlink(), target.join("worker.php").exists());
    std::fs::remove_file(&link).unwrap();

    assert_eq!(left, (Some(0), true, true));
}

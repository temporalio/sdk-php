use crate::support::project;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn check(directory: &Path, path: &str) -> Vec<u8> {
    Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(project())
        .arg("App\\TripBookingWorkflow")
        .arg(directory.join("model"))
        .arg(directory.join("options.json"))
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .output()
        .unwrap()
        .stdout
}

#[test]
fn a_second_check_takes_the_report_from_the_cache_and_starts_no_check() {
    let directory = twa::temp_directory("cache").unwrap();
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let starts = directory.join("starts");
    let checker = directory.join("bin/everystate");
    std::fs::write(&checker, format!("#!/bin/sh\necho \"$1\" >> '{}'\nexec '{}' \"$@\"\n", starts.display(), everystate.display())).unwrap();
    std::fs::set_permissions(&checker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let options = json!({
        "arguments": ["Anna"],
        "failures": { "bookFlight": ["full"], "cancelCar": ["busy"] },
        "standard": true,
        "invariants": { "ReportsTheOriginalFailure": "Status = \"failed\" => Result.previous.message = \"full\"" }
    });
    std::fs::write(directory.join("options.json"), options.to_string()).unwrap();

    let first = check(&directory, &path);
    std::fs::remove_file(&starts).unwrap();
    let second = check(&directory, &path);
    let second_starts = std::fs::read_to_string(&starts).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!((String::from_utf8(second).unwrap(), second_starts), (String::from_utf8(first).unwrap(), "-version\n".to_string()));
}

struct Race {
    directory: std::path::PathBuf,
    path: String,
}

impl Race {
    fn new(name: &str) -> Self {
        let directory = twa::temp_directory(name).unwrap();
        std::fs::create_dir_all(directory.join("bin")).unwrap();
        std::fs::write(directory.join("holds.json"), json!({"rules": {"Goal": {"never": {"status": "failed"}}}}).to_string()).unwrap();
        std::fs::write(directory.join("violated.json"), json!({"rules": {"Goal": {"never": "finished"}}}).to_string()).unwrap();
        let race = Self { path: std::env::var("PATH").unwrap(), directory };
        race.run("other", "holds.json", "");
        race
    }

    fn checker(&self, during: &str) -> String {
        let everystate = std::env::split_paths(&self.path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
        let script = format!(
            "#!/bin/sh\necho \"$1\" >> '{starts}'\nif [ \"$1\" = -json ] && [ ! -e '{done}' ]; then : > '{done}'\n{during}\nfi\nexec '{everystate}' \"$@\"\n",
            starts = self.directory.join("starts").display(),
            done = self.directory.join("done").display(),
            everystate = everystate.display()
        );
        std::fs::write(self.directory.join("bin/everystate"), script).unwrap();
        std::fs::set_permissions(self.directory.join("bin/everystate"), std::fs::Permissions::from_mode(0o755)).unwrap();
        format!("{}:{}", self.directory.join("bin").display(), self.path)
    }

    fn run(&self, output: &str, options: &str, during: &str) -> (Option<i32>, String, String) {
        let _ = std::fs::remove_file(self.directory.join("starts"));
        let _ = std::fs::remove_file(self.directory.join("done"));
        let result = Command::new(env!("CARGO_BIN_EXE_twa"))
            .arg("check")
            .arg(project())
            .arg("App\\TimerWorkflow")
            .arg(self.directory.join(output))
            .arg(self.directory.join(options))
            .env("PATH", self.checker(during))
            .output()
            .unwrap();
        let starts = std::fs::read_to_string(self.directory.join("starts")).unwrap_or_default();
        (result.status.code(), String::from_utf8(result.stdout).unwrap(), starts)
    }

    fn swap_lock(&self, output: &str) -> String {
        let output = self.directory.join(output);
        format!("mv '{0}/.lock' '{0}/.moved'; : > '{0}/.lock'", output.display())
    }

    fn swap_model(&self, output: &str) -> String {
        format!("cp '{}/TimerWorkflow.tla' '{}/'", self.directory.join("other").display(), self.directory.join(output).display())
    }
}

impl Drop for Race {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn a_writer_that_lost_its_directory_leaves_no_false_answer() {
    let race = Race::new("lost");
    let fresh = race.run("fresh", "violated.json", "");
    let during = format!("{}; {}", race.swap_lock("model"), race.swap_model("model"));

    let (status, _, _) = race.run("model", "violated.json", &during);
    let again = race.run("model", "violated.json", "");

    assert_eq!((status, fresh.0, &again), (Some(2), Some(1), &fresh));
}

#[test]
fn a_model_text_that_changed_during_the_check_is_not_kept() {
    let race = Race::new("text");
    let fresh = race.run("fresh", "violated.json", "");

    race.run("model", "violated.json", &race.swap_model("model"));
    let again = race.run("model", "violated.json", "");

    assert_eq!((fresh.0, &again), (Some(1), &fresh));
}

#[test]
fn a_lock_that_changed_during_the_check_keeps_no_answer() {
    let race = Race::new("lock");
    let fresh = race.run("fresh", "violated.json", "");

    let (status, _, _) = race.run("model", "violated.json", &race.swap_lock("model"));
    let again = race.run("model", "violated.json", "");

    assert_eq!((status, fresh.0, &again), (Some(2), Some(1), &fresh));
}

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use twa_model::export::MODULE;
use twa_model::reduction::NONE;

pub const CHECKER: &str = "everystate";
const RUNTIME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/runtime");
const SPECIFICATION: &str = include_str!("../worlds/specification.tla");
const PHP: &str = include_str!("../worlds/Php.tla");
const LANGUAGE: &str = include_str!("../../../twa-php/tla/LanguageValues.tla");
const OBJECTS: &str = include_str!("../../runtime/Objects.tla");
const CONSTANTS: &str = "SPECIFICATION Spec\nCONSTANTS\n    Null = PhpNull\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n";

pub struct Model {
    pub folder: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Size {
    pub distinct: u64,
    pub generated: u64,
    pub depth: u64,
}

impl Model {
    pub fn new(name: &str, world: &str, program: &str) -> Self {
        Self::with_files(name, world.replacen("@PROGRAM@", program, 1), "Php.tla", PHP)
    }

    pub fn of(name: &str, model: &str) -> Self {
        Self::with_files(name, model.into(), "Objects.tla", OBJECTS)
    }

    pub fn with_files(name: &str, world: String, file: &str, text: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(&folder).unwrap();
        for file in ["Values.tla", "PhpValues.tla", "Choices.tla", "Server.tla", "WorkflowRuntime.tla", "Sdk.tla"] {
            fs::copy(Path::new(RUNTIME).join(file), folder.join(file)).unwrap();
        }
        fs::write(folder.join("Graph.tla"), MODULE).unwrap();
        fs::write(folder.join("LanguageValues.tla"), LANGUAGE).unwrap();
        fs::write(folder.join("Reduction.tla"), NONE).unwrap();
        fs::write(folder.join(file), text).unwrap();
        fs::write(folder.join("Model.tla"), world.replacen("@SPECIFICATION@", SPECIFICATION, 1)).unwrap();

        Self { folder }
    }

    pub fn size(&self) -> Size {
        let report = self.run("size", "CONSTRAINT BeforeTheBound\nVIEW StateKey\n");
        assert_eq!(status(&report), "ok", "{report}");

        Size { distinct: number(&report, "distinct"), generated: number(&report, "generated"), depth: number(&report, "depth") }
    }

    pub fn verdict(&self, check: &str) -> String {
        status(&self.report(check)).into()
    }

    pub fn report(&self, check: &str) -> String {
        let text = if check == "StandardFinishes" {
            format!("CONSTANT Told <- Kinds\nPROPERTY {check}\n")
        } else {
            format!("INVARIANT {check}\n{}VIEW StateKey\n", if check == "BeforeTheBound" { "" } else { "CONSTRAINT BeforeTheBound\n" })
        };

        self.run(check, &text)
    }

    fn run(&self, name: &str, text: &str) -> String {
        self.run_module("Model.tla", name, text)
    }

    pub fn run_module(&self, module: &str, name: &str, text: &str) -> String {
        self.run_within("unlimited", module, name, text)
    }

    pub fn run_within(&self, seconds: &str, module: &str, name: &str, text: &str) -> String {
        let config = format!("{name}.cfg");
        fs::write(self.folder.join(&config), format!("{CONSTANTS}{text}")).unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", "ulimit -t \"$0\" && exec \"$@\"", seconds, CHECKER]);
        command.args(["-json", "-deadlock", "-workers", "1", "-Xmx3g", "-config", &config, module]).current_dir(&self.folder);

        String::from_utf8(command.output().unwrap().stdout).unwrap()
    }
}

pub fn status(report: &str) -> &str {
    after(report, "\"status\":\"").split('"').next().unwrap()
}

pub fn number(report: &str, name: &str) -> u64 {
    after(report, &format!("\"{name}\":")).split(|character: char| !character.is_ascii_digit()).next().unwrap().parse().unwrap()
}

pub fn after<'a>(report: &'a str, name: &str) -> &'a str {
    report.split_once(name).unwrap_or_else(|| panic!("{name} is not in {report}")).1
}

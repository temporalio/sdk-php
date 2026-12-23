use std::path::Path;
use std::process::Command;

struct Block {
    info: String,
    text: String,
}

fn first_day_blocks() -> Vec<Block> {
    let readme = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap();
    let section = readme.split_once("## First day").unwrap().1.split_once("\n## ").unwrap().0;
    let mut blocks = vec![];
    let mut lines = section.lines();
    while let Some(line) = lines.next() {
        let Some(info) = line.trim_start().strip_prefix("```") else {
            continue;
        };
        let indent = line.len() - line.trim_start().len();
        let mut text = String::new();
        for body in lines.by_ref() {
            if body.trim_start() == "```" {
                break;
            }
            text.push_str(body.get(indent..).unwrap_or_default());
            text.push('\n');
        }
        blocks.push(Block { info: info.to_string(), text });
    }
    blocks
}

#[test]
fn first_day_commands_print_the_outputs_of_the_readme() {
    let directory = twa::temp_directory("readme").unwrap();
    std::os::unix::fs::symlink(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"), directory.join("tests")).unwrap();
    let binaries = Path::new(env!("CARGO_BIN_EXE_twa")).parent().unwrap();
    let path = format!("{}:{}", binaries.display(), std::env::var("PATH").unwrap());
    let mut ran = vec![];
    let mut shown = vec![];
    for block in first_day_blocks() {
        match block.info.split_once(' ').unwrap_or((block.info.as_str(), "")) {
            ("json", file) => std::fs::write(directory.join(file), &block.text).unwrap(),
            ("bash", _) => {
                let output = Command::new("sh").arg("-c").arg(&block.text).current_dir(&directory).env("PATH", &path).output().unwrap();
                ran.push((block.text, String::from_utf8(output.stdout).unwrap()));
            }
            ("text", _) => {
                let command = ran.last().map(|(command, _): &(String, String)| command.clone()).unwrap_or_default();
                shown.push((command, block.text));
            }
            _ => {}
        }
    }
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(ran, shown);
}

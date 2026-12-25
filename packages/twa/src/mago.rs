use crate::{Finding, LintReport, lint_project};
use mago_extension::protocol::FrameKind;
use mago_extension::{Frame, PayloadReader, PayloadWriter};
use std::collections::HashMap;
use std::error::Error;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;
use std::thread;

const LINTER: [u8; 4] = *b"MLNT";
const LINTER_MAJOR: u16 = 1;
const ANALYZER: [u8; 4] = *b"MANA";
const ANALYZER_MAJOR: u16 = 2;
const DESCRIBE: u16 = 1;
const LINT_FILE: u16 = 2;
const RESPONSE: u16 = 0x8000;
const MAXIMUM_PAYLOAD: usize = u32::MAX as usize;
const WARNING_LEVEL: u8 = 3;
const ERROR_LEVEL: u8 = 4;
const PRIMARY: u8 = 1;
const DETERMINISM: u16 = 0;
const UNREADABLE: u16 = 1;
const TARGET: &str = "OpeningTag";
const ONLY_LINT: &str = "The twa worker answers only the lint requests of Mago.";
const STOPPED: &str = "The lint thread of the worker stopped.";

struct Issue {
    rule: u16,
    message: String,
    note: Option<String>,
    help: Option<&'static str>,
    span: Option<(u32, u32)>,
    line: u32,
}

type Files = HashMap<String, Vec<Issue>>;

pub fn serve(directory: &Path) -> Result<(), Box<dyn Error>> {
    let directory = directory.to_path_buf();
    let mut pending = Some(thread::spawn(move || issues(&directory)));
    let mut files = Files::new();
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = BufWriter::new(std::io::stdout().lock());
    while let Some(frame) = Frame::read_from(&mut input, MAXIMUM_PAYLOAD)? {
        let reply = match frame.kind {
            FrameKind::Shutdown => break,
            FrameKind::Request => match header(&frame.payload) {
                Some((LINTER, LINTER_MAJOR, DESCRIBE)) => Frame::response(frame.id, 0, describe()?),
                Some((ANALYZER, ANALYZER_MAJOR, DESCRIBE)) => Frame::response(frame.id, 0, no_analyzer_plugins()?),
                Some((LINTER, LINTER_MAJOR, LINT_FILE)) => {
                    if let Some(thread) = pending.take() {
                        files = thread.join().map_err(|_| STOPPED)??;
                    }
                    Frame::response(frame.id, 0, lint_file(&frame.payload, &files)?)
                }
                _ => Frame::error(frame.id, 0, ONLY_LINT.into()),
            },
            _ => continue,
        };
        reply.write_to(&mut output, MAXIMUM_PAYLOAD)?;
        output.flush()?;
    }

    Ok(())
}

fn issues(directory: &Path) -> crate::error::Result<Files> {
    let LintReport { findings, not_checked, .. } = lint_project(directory)?;
    let mut files = Files::new();
    for finding in findings {
        files.entry(finding.file.clone()).or_default().push(issue(finding));
    }
    for class in not_checked {
        files.entry(class.file).or_default().push(Issue { rule: UNREADABLE, message: class.message, note: None, help: None, span: None, line: class.line });
    }

    Ok(files)
}

fn issue(Finding { construct, reason, message, through, line, start, end, chain, .. }: Finding) -> Issue {
    let message_of_the_code = match through {
        Some(unknown) => format!("Workflow code uses {construct}: possible {reason} through {unknown}."),
        None => format!("Workflow code uses {construct}: {reason}."),
    };

    Issue {
        rule: DETERMINISM,
        message: message_of_the_code,
        note: Some(format!("Call chain: {}.", chain.join(" -> "))),
        help: Some(message),
        span: Some((start, end)),
        line,
    }
}

fn header(payload: &[u8]) -> Option<([u8; 4], u16, u16)> {
    let mut reader = PayloadReader::new(payload);
    let magic = reader.read_array::<4>("magic").ok()?;
    let major = reader.read_u16("major").ok()?;
    reader.read_u16("minor").ok()?;

    Some((magic, major, reader.read_u16("kind").ok()?))
}

fn writer(magic: [u8; 4], major: u16, kind: u16) -> PayloadWriter {
    let mut writer = PayloadWriter::new();
    writer.write_raw(&magic);
    writer.write_u16(major);
    writer.write_u16(0);
    writer.write_u16(kind | RESPONSE);
    writer.write_u16(0);
    writer
}

fn extension(magic: [u8; 4], major: u16) -> Result<PayloadWriter, Box<dyn Error>> {
    let mut writer = writer(magic, major, DESCRIBE);
    writer.write_u32(1);
    writer.write_string("twa")?;
    writer.write_string("twa")?;
    writer.write_string(env!("CARGO_PKG_VERSION"))?;
    writer.write_bool(false);

    Ok(writer)
}

fn no_analyzer_plugins() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = extension(ANALYZER, ANALYZER_MAJOR)?;
    writer.write_u32(0);

    Ok(writer.finish())
}

fn describe() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = extension(LINTER, LINTER_MAJOR)?;
    writer.write_u32(2);
    rule(
        &mut writer,
        "twa/determinism",
        "Workflow determinism",
        "Reports the code of a Temporal workflow that can give a different result on replay.",
        ERROR_LEVEL,
    )?;
    rule(&mut writer, "twa/unreadable", "Unreadable workflow", "Reports a workflow class that the determinism check cannot read.", WARNING_LEVEL)?;

    Ok(writer.finish())
}

fn rule(writer: &mut PayloadWriter, code: &str, name: &str, description: &str, level: u8) -> Result<(), Box<dyn Error>> {
    writer.write_string(code)?;
    writer.write_string(name)?;
    writer.write_string(description)?;
    writer.write_u8(level);
    writer.write_bool(true);
    writer.write_u32(1);
    writer.write_string(TARGET)?;

    Ok(())
}

fn lint_file(payload: &[u8], files: &Files) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = PayloadReader::new(payload);
    reader.read_raw(12, "header")?;
    let name = String::from_utf8_lossy(reader.read_bytes("file name")?).into_owned();
    let source = reader.read_bytes("file contents")?;
    let mut active = vec![];
    for _ in 0..reader.read_u16("active rules")? {
        active.push(reader.read_u16("active rule")?);
    }
    let found: Vec<_> = files.get(&name).into_iter().flatten().filter(|issue| active.contains(&issue.rule)).collect();
    let mut writer = writer(LINTER, LINTER_MAJOR, LINT_FILE);
    writer.write_u32(u32::try_from(found.len())?);
    for issue in found {
        let (start, end) = issue.span.unwrap_or_else(|| line_span(source, issue.line));
        writer.write_u16(issue.rule);
        writer.write_string(&issue.message)?;
        writer.write_u32(u32::from(issue.note.is_some()));
        if let Some(note) = &issue.note {
            writer.write_string(note)?;
        }
        writer.write_optional_string(issue.help)?;
        writer.write_optional_string(None)?;
        writer.write_u32(1);
        writer.write_u8(PRIMARY);
        writer.write_u32(start);
        writer.write_u32(end);
        writer.write_optional_string(None)?;
        writer.write_u32(0);
    }

    Ok(writer.finish())
}

fn line_span(source: &[u8], line: u32) -> (u32, u32) {
    let start = source.split_inclusive(|byte| *byte == b'\n').take(line as usize - 1).map(<[u8]>::len).sum::<usize>();
    let text = source[start..].split(|byte| *byte == b'\n').next().unwrap_or_default();
    let indent = text.iter().take_while(|byte| byte.is_ascii_whitespace()).count();
    let width = text.trim_ascii_end().len().max(indent);

    (u32::try_from(start + indent).unwrap_or(u32::MAX), u32::try_from(start + width).unwrap_or(u32::MAX))
}

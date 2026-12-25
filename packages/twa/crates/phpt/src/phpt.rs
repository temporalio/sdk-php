use std::collections::BTreeMap;

const UNREAD: [&str; 23] = [
    "ARGS",
    "CAPTURE_STDIO",
    "CGI",
    "COOKIE",
    "DEFLATE_POST",
    "ENV",
    "EXPECTF_EXTERNAL",
    "EXPECTHEADERS",
    "EXPECTREGEX_EXTERNAL",
    "EXPECT_EXTERNAL",
    "EXTENSIONS",
    "FILE_EXTERNAL",
    "FLAKY",
    "GET",
    "GZIP_POST",
    "PHPDBG",
    "POST",
    "POST_RAW",
    "PUT",
    "REDIRECTTEST",
    "STDIN",
    "XFAIL",
    "XLEAK",
];

pub enum Expected {
    Text(Vec<u8>),
    Marks(Vec<u8>),
    Regex(Vec<u8>),
}

pub struct Test {
    pub code: Vec<u8>,
    pub expected: Expected,
    pub ini: String,
    pub skip: String,
}

pub fn read(content: &[u8]) -> Result<Test, String> {
    let mut sections = sections(content);
    if let Some(name) = sections.keys().find(|name| UNREAD.contains(&name.as_str())) {
        return Err(format!("section {name}"));
    }
    let code = match (sections.remove("FILE"), sections.remove("FILEEOF")) {
        (Some(code), None) => code,
        (None, Some(mut code)) => {
            while matches!(code.last(), Some(b'\r' | b'\n')) {
                code.pop();
            }
            code
        }
        _ => return Err("section FILE absent".into()),
    };
    let expected = match (sections.remove("EXPECT"), sections.remove("EXPECTF"), sections.remove("EXPECTREGEX")) {
        (Some(text), None, None) => Expected::Text(normal(&text)),
        (None, Some(text), None) => Expected::Marks(normal(&text)),
        (None, None, Some(text)) => Expected::Regex(normal(&text)),
        _ => return Err("section EXPECT absent".into()),
    };
    let mut text = |name| String::from_utf8_lossy(&sections.remove(name).unwrap_or_default()).into_owned();

    Ok(Test { code, expected, ini: text("INI"), skip: text("SKIPIF") })
}

pub fn normal(text: &[u8]) -> Vec<u8> {
    let is_blank = |byte: &u8| b" \n\r\t\x0b\0".contains(byte);
    let start = text.iter().position(|byte| !is_blank(byte)).unwrap_or(text.len());
    let end = text.iter().rposition(|byte| !is_blank(byte)).map_or(start, |last| last + 1);
    let mut normal = Vec::with_capacity(end - start);
    for (position, byte) in text[start..end].iter().enumerate() {
        if *byte != b'\r' || text[start..end].get(position + 1) != Some(&b'\n') {
            normal.push(*byte);
        }
    }

    normal
}

fn sections(content: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut sections = BTreeMap::new();
    let mut current = String::new();
    let mut is_done = false;
    for line in content.split_inclusive(|byte| *byte == b'\n') {
        if let Some(name) = header(line) {
            current = name;
            is_done = false;
            sections.insert(current.clone(), vec![]);
            continue;
        }
        if !is_done {
            sections.entry(current.clone()).or_default().extend_from_slice(line);
        }
        is_done |= current.starts_with("FILE") && line.trim_ascii_end() == b"===DONE===";
    }

    sections
}

fn header(line: &[u8]) -> Option<String> {
    let rest = line.strip_prefix(b"--")?;
    let length = rest.iter().position(|byte| !byte.is_ascii_uppercase() && *byte != b'_')?;

    (length > 0 && rest[length..].starts_with(b"--")).then(|| String::from_utf8_lossy(&rest[..length]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(content: &str) -> String {
        String::from_utf8(read(content.as_bytes()).ok().unwrap().code).unwrap()
    }

    fn reason(content: &str) -> String {
        read(content.as_bytes()).err().unwrap()
    }

    #[test]
    fn code_is_the_file_section() {
        assert_eq!(code("--TEST--\nname\n--FILE--\n<?php\necho 1;\n--EXPECT--\n1\n"), "<?php\necho 1;\n");
    }

    #[test]
    fn code_ends_after_the_done_line() {
        assert_eq!(code("--TEST--\nname\n--FILE--\n<?php\n?>\n===DONE===\nmore\n--EXPECT--\n1\n"), "<?php\n?>\n===DONE===\n");
    }

    #[test]
    fn code_of_a_file_without_an_end_of_line_loses_the_last_line_breaks() {
        assert_eq!(code("--TEST--\nname\n--FILEEOF--\n<?php\n// end\r\n\n--EXPECT--\n1\n"), "<?php\n// end");
    }

    #[test]
    fn expected_text_loses_the_blanks_at_both_ends_and_the_carriage_returns() {
        assert_eq!(normal(b"\n a\r\nb\rc\t\n"), b"a\nb\rc");
    }

    #[test]
    fn section_that_the_runner_does_not_read_is_the_reason() {
        assert_eq!(reason("--TEST--\nname\n--POST--\na=1\n--FILE--\n<?php\n--EXPECT--\n1\n"), "section POST");
    }

    #[test]
    fn test_without_an_expected_output_is_out() {
        assert_eq!(reason("--TEST--\nname\n--FILE--\n<?php\n"), "section EXPECT absent");
    }
}

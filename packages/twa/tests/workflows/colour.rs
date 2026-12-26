use twa::graph::{Colour, spread};
use twa::php::{Project, Source};
use twa::temporal::BORDERS;
use twa::temporal::infected::infected;

pub fn colours(files: &[(&str, &str)], names: &[&str]) -> Vec<Option<Colour>> {
    let source = |(name, text): &(&str, &str)| Source {
        name: name.to_string(),
        text: text.as_bytes().to_vec(),
    };
    let sources = files.iter().map(source).collect();
    let project = Project::read(sources, BORDERS).expect("Mago reads the project");
    let infected: Vec<_> = infected(&project).into_keys().collect();
    let spread = spread(&project.graph, &infected);
    let functions = names.iter().map(|name| project.find(name));
    functions
        .map(|function| Some(spread.colour(function?)))
        .collect()
}

pub fn colours_of(lines: &[&str]) -> Vec<Option<Colour>> {
    let functions = lines.iter().enumerate();
    let functions = functions.map(|(row, line)| format!("function run{row}($x) {{ {line} }}\n"));
    let code: String = functions.collect();
    let names: Vec<_> = (0..lines.len()).map(|row| format!("run{row}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    colours(&[("app.php", &format!("<?php\n{code}"))], &names)
}

pub fn all_are(colour: Colour, lines: &[&str]) {
    assert_eq!(colours_of(lines), vec![Some(colour); lines.len()]);
}

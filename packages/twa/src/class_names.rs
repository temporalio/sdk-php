use crate::error::Result;
use crate::project::Project;
use crate::tla;
use indexmap::{IndexMap, IndexSet};

pub const SUBCLASSES_NAMED: &str = "SubclassesNamed";
const NO_CLASS: &str = r#"Assert(FALSE, "The model does not know the class name in instanceof. To check this code, give the option \"engine\": \"run\".")"#;

pub fn subclasses_named(project: &Project, throwables: &IndexMap<&str, &str>, module: &[String]) -> Result<String> {
    let mut cases = vec![];
    for name in class_names(module) {
        let mut names = vec![];
        for (short, class) in throwables {
            if project.is_a(class, name.trim_start_matches('\\'))? {
                names.push(tla::string(short));
            }
        }
        cases.push(format!("name = {} -> {}", tla::string(&name), tla::set(names)));
    }
    cases.push(format!("OTHER -> IF {NO_CLASS} THEN {{}} ELSE {{}}"));

    Ok(format!("{SUBCLASSES_NAMED}(name) ==\n    CASE {}", cases.join("\n      [] ")))
}

fn class_names(module: &[String]) -> IndexSet<String> {
    let texts = module.iter().flat_map(|part| part.split('"').skip(1).step_by(2));

    texts.filter(|text| is_class_name(text)).map(|text| text.replace("\\\\", "\\")).collect()
}

fn is_class_name(text: &str) -> bool {
    let mut parts = text.trim_start_matches("\\\\").split("\\\\");

    parts.all(|part| part.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_') && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

use std::env;
use std::error::Error;
use std::path::Path;
use twa::php::{Project, sources};
use twa::report::report;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [folder, names @ ..] = arguments.as_slice() else {
        return Err("usage: twa <project folder> <infected function>...".into());
    };
    let project = Project::read(sources(Path::new(folder))?)?;
    let find = |name: &String| {
        project
            .find(name)
            .ok_or(format!("the project has no function {name}"))
    };
    let infected = names.iter().map(find).collect::<Result<Vec<_>, _>>()?;
    print!("{}", report(&project, &infected));
    Ok(())
}

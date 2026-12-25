use twa::graph::{Colour, FunctionId, spread};
use twa::php::{Project, Source};
use twa::temporal::BORDERS;

pub fn read(files: &[(&str, &str)]) -> Project {
    let source = |(name, text): &(&str, &str)| Source {
        name: name.to_string(),
        text: text.as_bytes().to_vec(),
    };
    Project::read(files.iter().map(source).collect(), BORDERS).expect("Mago reads the project")
}

pub fn infected(project: &Project) -> Vec<FunctionId> {
    ["time", "uniqid"]
        .iter()
        .filter_map(|name| project.find(name))
        .collect()
}

pub fn colours(files: &[(&str, &str)]) -> Vec<(String, Colour)> {
    let project = read(files);
    let spread = spread(&project.graph, &infected(&project));
    let name = |function: &FunctionId| project.graph.function(*function).name.clone();
    project
        .own
        .iter()
        .map(|function| (name(function), spread.colour(*function)))
        .collect()
}

pub fn colour_of(name: &str, files: &[(&str, &str)]) -> Option<Colour> {
    colours(files)
        .into_iter()
        .find(|(function, _)| function == name)
        .map(|(_, colour)| colour)
}

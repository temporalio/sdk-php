use indexmap::IndexMap;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use twa::{Model, parse_value};

pub struct Specification {
    directory: PathBuf,
    file: PathBuf,
}

pub struct Graph {
    pub initial: String,
    pub states: HashMap<String, State>,
    pub edges: IndexMap<String, Vec<String>>,
}

pub struct State {
    pub batch: Vec<Value>,
    pub commands: Vec<Value>,
}

impl Specification {
    pub fn new(model: &Model) -> Self {
        let directory = twa::temp_directory("specification").unwrap();
        let file = model.save(&directory).unwrap();

        Self { directory, file }
    }

    fn run(&self, arguments: &[&str]) -> (i32, String) {
        let output = Command::new("everystate").args(arguments).arg(&self.file).current_dir(&self.directory).output().unwrap();

        (output.status.code().unwrap(), String::from_utf8([output.stdout, output.stderr].concat()).unwrap())
    }

    pub fn check(&self) -> Value {
        serde_json::from_str(&self.run(&["-json"]).1).unwrap()
    }

    pub fn conform(&self, trace: &[Value]) -> i32 {
        let lines: Vec<_> = trace.iter().map(Value::to_string).collect();
        std::fs::write(self.directory.join("trace.jsonl"), lines.join("\n")).unwrap();

        let (code, output) = self.run(&["conform", "-trace", "trace.jsonl"]);
        println!("{output}");

        code
    }

    pub fn graph(&self) -> Graph {
        let (code, output) = self.run(&["-deadlock", "-dump", "dot", "graph.dot"]);
        assert_eq!(code, 0, "{output}");

        Graph::parse(&std::fs::read_to_string(self.directory.join("graph.dot")).unwrap())
    }
}

impl Drop for Specification {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.directory).unwrap();
    }
}

impl Graph {
    fn parse(dot: &str) -> Self {
        let mut graph = Self { initial: String::new(), states: HashMap::new(), edges: IndexMap::new() };
        for line in dot.lines() {
            if let Some((id, rest)) = line.split_once(" [label=\"/\\\\ batch = ") {
                let (label, _) = rest.rsplit_once('"').unwrap();
                let label = label.replace("\\\\", "\u{0}").replace("\\\"", "\"").replace("\\n", "\n").replace('\u{0}', "\\");
                let (batch, state) = label.split_once("/\\ state = ").unwrap();
                let (batch, mut state) = (parse_value(batch), parse_value(state));
                let list = |value: Value| value.as_array().cloned().unwrap();
                graph.states.insert(id.into(), State { batch: list(batch), commands: list(state["commands"].take()) });
                if rest.ends_with("style = filled]") {
                    graph.initial = id.into();
                }
            } else if let Some((from, rest)) = line.split_once(" -> ") {
                let to = rest.split([' ', ';']).next().unwrap();
                if from != to {
                    graph.edges.entry(from.into()).or_default().push(to.into());
                }
            }
        }

        graph
    }

    pub fn paths(&self) -> Vec<Vec<&State>> {
        let mut result = vec![];
        self.extend(&self.initial, &mut vec![], &mut result);

        result
    }

    pub fn transitions(&self) -> Vec<Vec<&State>> {
        let mut routes = HashMap::from([(self.initial.as_str(), vec![])]);
        let mut queue = VecDeque::from([self.initial.as_str()]);
        let mut result = vec![];
        let mut covered = HashSet::new();
        while let Some(from) = queue.pop_front() {
            for to in self.next(from) {
                if !routes.contains_key(to.as_str()) {
                    let route: Vec<&str> = routes[from].iter().copied().chain([to.as_str()]).collect();
                    routes.insert(to, route);
                    queue.push_back(to);
                }
            }
        }
        for (from, to) in self.edges.iter().flat_map(|(from, next)| next.iter().map(move |to| (from.as_str(), to.as_str()))) {
            if covered.contains(&(from, to)) {
                continue;
            }
            let mut route = routes[from].clone();
            let mut edge = Some((from, to));
            while let Some((from, to)) = edge {
                covered.insert((from, to));
                route.push(to);
                edge = self.next(to).iter().map(|next| (to, next.as_str())).find(|edge| !covered.contains(edge));
            }
            result.push(route.into_iter().map(|id| &self.states[id]).collect());
        }

        result
    }

    fn next(&self, id: &str) -> &[String] {
        self.edges.get(id).map_or(&[], Vec::as_slice)
    }

    fn extend<'a>(&'a self, id: &str, path: &mut Vec<&'a State>, result: &mut Vec<Vec<&'a State>>) {
        let Some(next) = self.edges.get(id) else {
            result.push(path.clone());
            return;
        };
        for id in next {
            path.push(&self.states[id]);
            self.extend(id, path, result);
            path.pop();
        }
    }
}

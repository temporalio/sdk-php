use super::constructs::CONSTRUCTS;
use super::families::Families;
use super::project::Project;
use super::rows::Linked;
use crate::flow::Tree;
use crate::graph::{Function, FunctionId, Graph, Place};
use foldhash::HashMap;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::function_like::{FunctionLikeKind, FunctionLikeMetadata};
use mago_database::file::{File, FileId};
use mago_span::Span;
use mago_word::{Word, ascii_lowercase_word, empty_word};
use std::cmp::Reverse;
use std::sync::Arc;

pub type Name = (Word, Word);

const WHOLE_FILE: u32 = 0;

#[derive(Default)]
pub struct Functions {
    rows: Vec<Function>,
    own: Vec<FunctionId>,
    main_of_files: Vec<FunctionId>,
    starts: HashMap<(FileId, u32), FunctionId>,
    ids: HashMap<Name, FunctionId>,
    names: HashMap<FunctionId, Name>,
    static_state: Vec<FunctionId>,
}

struct Definition {
    name: Option<String>,
    span: Span,
    name_start: u32,
}

impl Functions {
    pub fn native(prelude: &CodebaseMetadata) -> Self {
        let mut functions = Self::default();
        let mut definitions = function_definitions(prelude, false);
        definitions.sort_by(|left, right| left.name.cmp(&right.name));
        for definition in definitions {
            functions.add(
                definition.span,
                Function {
                    name: definition.name.unwrap_or_default(),
                    place: None,
                    container: None,
                },
            );
        }
        for name in CONSTRUCTS {
            functions.add_construct(name);
        }
        functions
    }

    pub fn without_a_body(
        &self,
        is_closed: fn(&str) -> bool,
    ) -> impl Iterator<Item = (FunctionId, &str)> {
        let rows = self.rows.iter().enumerate();
        let known_by_name = rows.filter(move |(_, function)| {
            let place = function.place.as_ref();
            place.is_none_or(|place| is_closed(&place.file))
        });
        known_by_name.map(|(row, function)| (FunctionId::new(row), function.name.as_str()))
    }

    pub fn add_file(
        &mut self,
        file: &File,
        metadata: &CodebaseMetadata,
        is_closed: fn(&str) -> bool,
    ) {
        let path: Arc<str> = String::from_utf8_lossy(&file.name).into();
        let first = self.rows.len();
        let main = FunctionId::new(first);
        let place = Place {
            file: Arc::clone(&path),
            line: 1,
        };
        self.rows.push(Function {
            name: path.to_string(),
            place: Some(place),
            container: None,
        });
        self.starts.insert((file.id, WHOLE_FILE), main);

        let with_documented = is_closed(&path);
        let mut definitions = function_definitions(metadata, with_documented);
        definitions.extend(hook_definitions(metadata));
        definitions.sort_by_key(|definition| {
            (
                definition.span.start.offset,
                Reverse(definition.span.end.offset),
            )
        });
        let mut around = vec![(u32::MAX, main)];
        for definition in definitions {
            around.retain(|(end, _)| *end > definition.span.start.offset);
            let line = file.line_number(definition.name_start) + 1;
            let outer = around[around.len() - 1].1;
            let place = Some(Place {
                file: Arc::clone(&path),
                line,
            });
            let function = match definition.name {
                Some(name) => Function {
                    name,
                    place,
                    container: None,
                },
                None => {
                    let name = format!("{{closure:{}:{line}}}", self.rows[outer.row()].name);
                    Function {
                        name,
                        place,
                        container: Some(outer),
                    }
                }
            };
            let id = self.add(definition.span, function);
            around.push((definition.span.end.offset, id));
        }
        if file.file_type.is_host() {
            self.own
                .extend((first + 1..self.rows.len()).map(FunctionId::new));
            self.main_of_files.push(main);
        }
    }

    pub fn bind(&mut self, codebase: &CodebaseMetadata) {
        for (name, metadata) in &codebase.function_likes {
            if let Some(id) = self.starts.get(&start(metadata.span)) {
                self.ids.insert(*name, *id);
                let kept = self.names.entry(*id).or_insert(*name);
                *kept = (*kept).max(*name);
            }
        }
    }

    pub fn by_name(&self, name: &Name) -> Option<FunctionId> {
        self.ids.get(name).copied()
    }

    pub fn at(&self, span: Span) -> Option<FunctionId> {
        self.starts.get(&start(span)).copied()
    }

    pub fn main_of(&self, file: &File) -> FunctionId {
        self.starts[&(file.id, WHOLE_FILE)]
    }

    pub fn name_of(&self, id: FunctionId) -> Option<&Name> {
        self.names.get(&id)
    }

    pub fn outermost(&self, id: FunctionId) -> FunctionId {
        let container = |id: &FunctionId| self.rows[id.row()].container;
        std::iter::successors(Some(id), container)
            .last()
            .unwrap_or(id)
    }

    pub fn row(&self, id: FunctionId) -> &Function {
        &self.rows[id.row()]
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn into_project(
        mut self,
        linked: Linked,
        trees: Vec<(FunctionId, Tree)>,
        families: Families,
    ) -> Project {
        self.rows.extend(linked.exact);
        let graph = Graph::new(self.rows, linked.calls);
        let with_code = self
            .main_of_files
            .into_iter()
            .filter(|main| !graph.calls_of(*main).is_empty());
        let mut own = self.own;
        own.extend(with_code);
        own.sort_unstable();
        Project {
            graph,
            own,
            starts: linked.starts,
            general: linked.general,
            ids: self.ids,
            static_state: self.static_state,
            families,
            trees: trees.into_iter().collect(),
        }
    }

    pub fn add_static_state(&mut self, name: &str) -> FunctionId {
        let id = self.add_without_a_place(name);
        self.static_state.push(id);
        id
    }

    pub fn add_default_value(&mut self, of: FunctionId) -> FunctionId {
        let id = FunctionId::new(self.rows.len());
        self.rows.push(Function {
            container: Some(of),
            ..self.row(of).clone()
        });
        if self.own.binary_search(&of).is_ok() {
            self.own.push(id);
        }
        id
    }

    fn add_construct(&mut self, name: &str) {
        let id = self.add_without_a_place(name);
        self.ids.insert(name_of(name), id);
    }

    fn add_without_a_place(&mut self, name: &str) -> FunctionId {
        let id = FunctionId::new(self.rows.len());
        self.rows.push(Function {
            name: name.to_string(),
            place: None,
            container: None,
        });
        id
    }

    fn add(&mut self, span: Span, function: Function) -> FunctionId {
        let id = FunctionId::new(self.rows.len());
        self.rows.push(function);
        self.starts.insert(start(span), id);
        id
    }
}

pub fn name_of(text: &str) -> Name {
    let text = text.trim_start_matches('\\');
    let (class, function) = text.rsplit_once("::").unwrap_or(("", text));
    let class = if class.is_empty() {
        empty_word()
    } else {
        ascii_lowercase_word(class.as_bytes())
    };
    (class, ascii_lowercase_word(function.as_bytes()))
}

fn start(span: Span) -> (FileId, u32) {
    (span.file_id, span.start.offset)
}

fn function_definitions(metadata: &CodebaseMetadata, with_documented: bool) -> Vec<Definition> {
    let functions = metadata.function_likes.iter().filter(|(_, function)| {
        !is_abstract(function) && (with_documented || !function.flags.is_magic_method())
    });
    let definitions = functions.map(|((class, _), function)| Definition {
        name: match function.kind {
            FunctionLikeKind::Closure | FunctionLikeKind::ArrowFunction => None,
            FunctionLikeKind::Function => Some(function.original_name.to_string()),
            FunctionLikeKind::Method => {
                let class = metadata
                    .class_likes
                    .get(class)
                    .map_or(*class, |class| class.original_name);
                Some(format!("{class}::{}", function.original_name))
            }
        },
        span: function.span,
        name_start: function.name_span.unwrap_or(function.span).start.offset,
    });
    definitions.collect()
}

fn hook_definitions(metadata: &CodebaseMetadata) -> Vec<Definition> {
    let mut definitions = vec![];
    for class in metadata.class_likes.values() {
        for (property, data) in &class.properties {
            for hook in data.hooks.values().filter(|hook| !hook.is_abstract) {
                let name = Some(format!(
                    "{}::{property}::{}",
                    class.original_name, hook.name
                ));
                definitions.push(Definition {
                    name,
                    span: hook.span,
                    name_start: hook.span.start.offset,
                });
            }
        }
    }
    definitions
}

fn is_abstract(function: &FunctionLikeMetadata) -> bool {
    let method = function.method_metadata.as_ref();
    method.is_some_and(|method| method.is_abstract)
}

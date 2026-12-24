use crate::ast::{
    Argument, At, Attribute, Class, ClassKind, Constant, Expr, Function, Hint, Kind as StatementKind, Node, Operator, Property, Statement, Visibility,
};
use crate::compiler::CONSTRUCTOR;
use crate::error::{Error, INSTALL, MAX_NESTING, Nesting, Result, nested_json, read_file};
use crate::loadable::accept_loadable;
use crate::lookup::Lookup;
use crate::parser;
use crate::prelude::{self, PRELUDE};
use crate::sdk::accept_sdk;
use crate::types::argument;
use crate::unlisted::Unlisted;
use indexmap::IndexMap;
use serde_json::Value;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

pub const NOT_CONSTANT: &str = "The expression is not constant";
const THROWABLE: &str = "Throwable";
const WORKFLOW_METHOD: &str = "Temporal\\Workflow\\WorkflowMethod";
const WORKFLOW_INTERFACE: &str = "Temporal\\Workflow\\WorkflowInterface";
const WORKFLOW_NAMESPACE: &[u8] = b"Temporal\\Workflow";

const BUILT_IN: &[(&str, &str)] = &[
    (THROWABLE, "Stringable"),
    ("Iterator", "Traversable"),
    ("IteratorAggregate", "Traversable"),
    ("BackedEnum", "UnitEnum"),
    ("Exception", THROWABLE),
    ("Error", THROWABLE),
    ("ErrorException", "Exception"),
    ("JsonException", "Exception"),
    ("LogicException", "Exception"),
    ("RuntimeException", "Exception"),
    ("BadFunctionCallException", "LogicException"),
    ("BadMethodCallException", "BadFunctionCallException"),
    ("DomainException", "LogicException"),
    ("InvalidArgumentException", "LogicException"),
    ("LengthException", "LogicException"),
    ("OutOfRangeException", "LogicException"),
    ("OutOfBoundsException", "RuntimeException"),
    ("OverflowException", "RuntimeException"),
    ("RangeException", "RuntimeException"),
    ("UnderflowException", "RuntimeException"),
    ("UnexpectedValueException", "RuntimeException"),
    ("ArithmeticError", "Error"),
    ("DivisionByZeroError", "ArithmeticError"),
    ("AssertionError", "Error"),
    ("TypeError", "Error"),
    ("ArgumentCountError", "TypeError"),
    ("ValueError", "Error"),
    ("UnhandledMatchError", "Error"),
];

thread_local! {
    static LINT_PROJECT: RefCell<Option<Project>> = const { RefCell::new(None) };
}

pub(crate) struct ProjectIndex {
    directory: PathBuf,
    roots: Vec<(String, PathBuf)>,
    own: Vec<(String, PathBuf)>,
    listed: Vec<(PathBuf, bool)>,
    unlisted: OnceLock<Unlisted>,
    listing: OnceLock<Listing>,
    workflows: OnceLock<Result<Workflows>>,
}

type Workflows = BTreeMap<String, (PathBuf, Option<Error>)>;
type StaticWrites = Rc<Vec<StaticWrite>>;
type StaticWrite = (Option<String>, String, At);
type PropertyTable = Rc<IndexMap<String, Property>>;
type MethodTable = Rc<HashMap<String, Rc<Function>>>;

#[derive(Default)]
struct Listing {
    files: HashMap<String, PathBuf>,
    own: HashSet<String>,
    functions: HashSet<String>,
}

#[derive(Clone)]
pub struct Project {
    pub directory: PathBuf,
    index: Arc<ProjectIndex>,
    classes: Rc<RefCell<HashMap<String, Option<Rc<Class>>>>>,
    functions: Rc<RefCell<HashSet<String>>>,
    visiting: Rc<RefCell<Vec<String>>>,
    static_writes: Rc<RefCell<Option<StaticWrites>>>,
    property_tables: Rc<RefCell<HashMap<String, PropertyTable>>>,
    method_tables: Rc<RefCell<HashMap<String, MethodTable>>>,
    pub(crate) start_methods: Rc<RefCell<HashMap<String, Rc<Function>>>>,
    lookup: Lookup,
}

pub fn short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}

impl Project {
    pub fn open(directory: &Path) -> Result<Self> {
        if let Some(project) = LINT_PROJECT.take().filter(|project| project.directory == directory) {
            return Ok(project);
        }
        if !directory.is_dir() {
            let state = if directory.exists() { "is a file" } else { "does not exist" };
            return Err(Error::Project(format!("The project directory {} {state}. Give the directory of a Composer project.", directory.display())));
        }
        let mut roots = vec![];
        let mut listed = vec![];
        let manifest = read(&directory.join("composer.json"))?;
        for key in ["autoload", "autoload-dev"] {
            collect(&manifest[key], directory, &mut roots);
            list(&manifest[key], directory, true, &mut listed);
        }
        let own = roots.clone();
        let composer = directory.join("vendor/composer");
        let path = composer.join("installed.json");
        let installed = if path.try_exists()? { read(&path)? } else { Value::Null };
        for package in installed["packages"].as_array().into_iter().flatten() {
            if let Some(path) = package["install-path"].as_str() {
                collect(&package["autoload"], &composer.join(path), &mut roots);
                list(&package["autoload"], &composer.join(path), false, &mut listed);
            }
        }
        roots.sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));

        Ok(Self::from_index(Arc::new(ProjectIndex {
            directory: directory.to_path_buf(),
            roots,
            own,
            listed,
            unlisted: OnceLock::new(),
            listing: OnceLock::new(),
            workflows: OnceLock::new(),
        })))
    }

    pub(crate) fn from_index(index: Arc<ProjectIndex>) -> Self {
        Self {
            directory: index.directory.clone(),
            index,
            classes: Rc::default(),
            functions: Rc::default(),
            visiting: Rc::default(),
            static_writes: Rc::default(),
            property_tables: Rc::default(),
            method_tables: Rc::default(),
            start_methods: Rc::default(),
            lookup: Lookup::default(),
        }
    }

    pub(crate) fn index(&self) -> Arc<ProjectIndex> {
        Arc::clone(&self.index)
    }

    pub(crate) fn lint(&self, class: &str) -> Result<Vec<crate::Finding>> {
        LINT_PROJECT.set(Some(self.clone()));
        crate::lint(&self.directory, class)
    }

    pub(crate) fn declared_once(&self, class: &str) -> Result<()> {
        let workflows = self.index.workflows.get_or_init(|| Self::from_index(self.index()).read_workflows());
        let refused = workflows.iter().flatten().find_map(|(name, (_, error))| error.as_ref().filter(|_| name.eq_ignore_ascii_case(class)));

        refused.map_or(Ok(()), |error| Err(error.clone()))
    }

    pub(crate) fn workflows(&self) -> Result<Workflows> {
        self.index.workflows.get_or_init(|| self.read_workflows()).clone()
    }

    fn read_workflows(&self) -> Result<Workflows> {
        let vendor = self.directory.join("vendor");
        let mut paths = BTreeSet::new();
        for (_, root) in &self.index.own {
            paths.extend(walk(root)?.into_iter().filter(|path| !path.starts_with(&vendor) && path.extension().is_some_and(|ext| ext == "php")));
        }
        paths.extend(self.index.listed.iter().filter(|(path, is_own)| *is_own && !path.starts_with(&vendor)).map(|(path, _)| path.clone()));
        let mut files = Vec::new();
        for path in paths {
            files.push((Cow::Owned(read_file(&path)?), Some(path)));
        }
        let unlisted = self.unlisted();
        files.extend(unlisted.texts().iter().map(|(path, text)| (Cow::Borrowed(text.as_slice()), Some(path.clone()))));
        let mut names = vec![short_name(WORKFLOW_INTERFACE).to_string()];
        let mut candidates = Vec::new();
        let mut declared: HashMap<String, BTreeSet<PathBuf>> = HashMap::new();
        let mut workflows = BTreeMap::new();
        names.extend(self.workflows_of_packages(&files));
        let mut found = true;
        while found {
            found = false;
            for (text, path) in &mut files {
                let Some(path) = path.take_if(|_| names.iter().any(|name| text.windows(name.len()).any(|token| token == name.as_bytes()))) else {
                    continue;
                };
                found = true;
                let relative = path.strip_prefix(&self.directory).unwrap_or(&path).to_path_buf();
                let classes = match parser::parse(&path, &self.directory) {
                    Ok((classes, _)) => classes,
                    Err(error) => {
                        let class = self.index.own.iter().find_map(|(prefix, root)| {
                            Some(format!("{prefix}{}", path.strip_prefix(root).ok()?.with_extension("").to_string_lossy().replace('/', "\\")))
                        });
                        workflows.insert(class.unwrap_or_else(|| relative.display().to_string()), (relative, Some(error)));
                        continue;
                    }
                };
                let is_unlisted = unlisted.contains(&path);
                for class in classes.into_iter().filter(|class| !is_unlisted || !self.is_autoloaded(&class.name)) {
                    let is_marked = attribute([&class.attributes], WORKFLOW_INTERFACE).is_some();
                    if is_marked || class.parents.iter().any(|parent| names.iter().any(|name| name == short_name(parent))) {
                        names.push(short_name(&class.name).to_string());
                    }
                    if class.kind == ClassKind::Class && !class.is_abstract && !class.name.contains(parser::ANONYMOUS) {
                        candidates.push((class.name.clone(), relative.clone()));
                    }
                    declared.entry(class.name.to_ascii_lowercase()).or_default().insert(relative.clone());
                    if !is_unlisted || self.outside(&class.name).is_ok() {
                        self.classes.borrow_mut().insert(class.name.to_ascii_lowercase(), Some(Rc::new(class)));
                    }
                }
            }
        }
        for (name, path) in candidates {
            if !self.lineage(&name).map_or(true, |lineage| lineage.iter().any(|class| attribute([&class.attributes], WORKFLOW_INTERFACE).is_some())) {
                continue;
            }
            if let Some(files) = declared.get(&name.to_ascii_lowercase()).filter(|files| files.len() > 1) {
                let files: Vec<_> = files.iter().map(|file| file.display().to_string()).collect();
                let error = Error::declared_twice(&name, &files);
                workflows.insert(name, (path, Some(error)));
            } else if !self.loads(&name, &self.directory.join(&path)) {
                let file = path.display();
                let expected =
                    self.index.own.iter().find_map(|(prefix, root)| Some(root.join(format!("{}.php", name.strip_prefix(prefix.as_str())?.replace('\\', "/")))));
                let message = match expected {
                    Some(expected) => format!(
                        "Composer cannot load the class {name} from {file}. Move the class to {}, or add {file} to autoload in composer.json.",
                        expected.strip_prefix(&self.directory).unwrap_or(&expected).display()
                    ),
                    None => format!("Composer cannot load the class {name} from {file}. Add {file} to autoload in composer.json."),
                };
                workflows.insert(name, (path, Some(Error::Project(message))));
            } else {
                workflows.insert(name, (path, None));
            }
        }
        Ok(workflows)
    }

    fn workflows_of_packages(&self, files: &[(Cow<[u8]>, Option<PathBuf>)]) -> Vec<String> {
        let mut names = vec![];
        for path in files
            .iter()
            .filter(|(text, _)| text.windows(WORKFLOW_NAMESPACE.len()).any(|token| token == WORKFLOW_NAMESPACE))
            .filter_map(|(_, path)| path.as_ref())
        {
            let Ok((classes, _)) = parser::parse(path, &self.directory) else { continue };
            for parent in classes.iter().flat_map(|class| &class.parents).filter(|parent| !self.is_own(parent)) {
                if self.lineage(parent).is_ok_and(|lineage| lineage.iter().any(|class| attribute([&class.attributes], WORKFLOW_INTERFACE).is_some())) {
                    names.push(short_name(parent).to_string());
                }
            }
        }

        names
    }

    fn locate(&self, name: &str) -> Option<(usize, PathBuf)> {
        self.lookup.find(&self.index.roots, name)
    }

    fn loads(&self, name: &str, file: &Path) -> bool {
        let same = |other: &Path| other.canonicalize().ok().is_some_and(|other| file.canonicalize().is_ok_and(|file| file == other));

        self.locate(name).is_some_and(|(_, located)| same(&located))
            || self.listing().files.get(&name.to_ascii_lowercase()).is_some_and(|listed| same(listed))
            || self.outside(name).is_ok_and(|found| found.is_some_and(|found| same(&found)))
    }

    pub fn class(&self, name: &str) -> Result<Rc<Class>> {
        self.find(name)?.ok_or_else(|| Error::Project(format!("The class {name} does not exist.")))
    }

    pub fn find(&self, name: &str) -> Result<Option<Rc<Class>>> {
        if is_built_in(name) {
            return Ok(None);
        }
        let key = name.to_ascii_lowercase();
        if let Some(class) = self.classes.borrow().get(&key) {
            return readable(class.clone());
        }
        let source = match name {
            PRELUDE => Some(parser::parse_text(prelude::SOURCE.into(), Path::new(prelude::PRELUDE_FILE), &self.directory)?),
            _ => self.locate(name).map(|(_, path)| parser::parse(&path, &self.directory)).transpose()?,
        };
        if let Some((classes, functions)) = source {
            self.functions.borrow_mut().extend(functions);
            for class in classes {
                self.classes.borrow_mut().insert(class.name.to_ascii_lowercase(), Some(Rc::new(class)));
            }
        }
        if !self.classes.borrow().contains_key(&key)
            && let Some(path) = self.listing().files.get(&key)
        {
            self.read_listed(path);
        }
        if !self.classes.borrow().contains_key(&key)
            && let Some(path) = self.outside(name)?
        {
            let (classes, functions) = parser::parse(&path, &self.directory)?;
            self.functions.borrow_mut().extend(functions);
            for class in classes.into_iter().filter(|class| !self.is_autoloaded(&class.name)) {
                self.classes.borrow_mut().insert(class.name.to_ascii_lowercase(), Some(Rc::new(class)));
            }
        }

        readable(self.classes.borrow_mut().entry(key).or_insert(None).clone())
    }

    pub fn is_own(&self, name: &str) -> bool {
        if is_built_in(name) {
            return false;
        }
        if name == PRELUDE {
            return true;
        }
        match self.locate(name) {
            Some((root, _)) => self.index.own.contains(&self.index.roots[root]),
            None => self.listing().own.contains(&name.to_ascii_lowercase()) || self.is_loaded_from_own_file(name) || self.is_unlisted(name),
        }
    }

    fn is_unlisted(&self, name: &str) -> bool {
        match self.find(name) {
            Ok(Some(class)) => self.unlisted().contains(&self.directory.join(&*class.file)),
            Ok(None) => false,
            Err(_) => !self.is_autoloaded(name),
        }
    }

    fn is_loaded_from_own_file(&self, name: &str) -> bool {
        let classes = self.classes.borrow();
        let Some(Some(class)) = classes.get(&name.to_ascii_lowercase()) else {
            return false;
        };
        let path = self.directory.join(&*class.file);

        self.index.own.iter().any(|(_, root)| path.starts_with(root))
    }

    fn listing(&self) -> &Listing {
        self.index.listing.get_or_init(|| listing(&self.index.listed, &self.directory))
    }

    fn unlisted(&self) -> &Unlisted {
        self.index.unlisted.get_or_init(|| {
            let listed: HashSet<_> = self.index.listed.iter().filter(|(_, is_own)| *is_own).map(|(path, _)| path.as_path()).collect();
            Unlisted::below(&self.directory, |path| listed.contains(path) || self.index.own.iter().any(|(_, root)| path.starts_with(root)))
        })
    }

    fn has_own_prefix(&self, name: &str) -> bool {
        self.index.own.iter().any(|(prefix, _)| name.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix)))
    }

    fn is_autoloaded(&self, name: &str) -> bool {
        self.has_own_prefix(name) || self.autoloaded(name).is_some()
    }

    fn outside(&self, name: &str) -> Result<Option<PathBuf>> {
        if self.is_autoloaded(name) { Ok(None) } else { self.unlisted().declaring(name, &self.directory) }
    }

    fn read_listed(&self, path: &Path) {
        let Ok((classes, _)) = parser::parse(path, &self.directory) else {
            return;
        };
        let files = &self.listing().files;
        for class in classes
            .into_iter()
            .filter(|class| class.name.contains(parser::ANONYMOUS) || files.get(&class.name.to_ascii_lowercase()).is_some_and(|first| first == path))
        {
            self.classes.borrow_mut().entry(class.name.to_ascii_lowercase()).or_insert_with(|| Some(Rc::new(class)));
        }
    }

    pub fn function(&self, at: &At, name: &str, fallback: Option<&str>) -> Result<String> {
        let listed = &self.listing().functions;
        let functions = self.functions.borrow();
        let defined = |name: &&str| listed.contains(&name.to_ascii_lowercase()) || functions.contains(&name.to_ascii_lowercase());
        if let Some(defined) = [Some(name), fallback].into_iter().flatten().find(defined) {
            return Err(Error::at(at, format!("Unsupported call of the user function {defined}()")));
        }

        Ok(fallback.unwrap_or(name).to_ascii_lowercase())
    }

    pub fn static_write(&self, declaring: &str, name: &str) -> Result<Option<At>> {
        if self.static_writes.borrow().is_none() {
            let writes = Rc::new(self.read_static_writes()?);
            *self.static_writes.borrow_mut() = Some(writes);
        }
        let writes = self.static_writes.borrow().clone().unwrap_or_default();
        for (class, written, at) in writes.iter() {
            if written != name && written != ANY_STATIC_PROPERTY {
                continue;
            }
            let related = match class {
                Some(class) => self.is_a(class, declaring)? || self.is_a(declaring, class)?,
                None => true,
            };
            if related {
                return Ok(Some(at.clone()));
            }
        }

        Ok(None)
    }

    fn read_static_writes(&self) -> Result<Vec<StaticWrite>> {
        let vendor = self.directory.join("vendor");
        let mut paths = BTreeSet::new();
        for root in std::iter::once(&self.directory).chain(self.index.own.iter().map(|(_, root)| root).filter(|root| root.exists())) {
            paths.extend(walk(root).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", root.display())))?);
        }
        paths.extend(self.index.listed.iter().filter(|(_, is_own)| *is_own).map(|(path, _)| path.clone()));
        let mut writes = vec![];
        for path in paths.into_iter().filter(|path| !path.starts_with(&vendor) && path.extension().is_some_and(|extension| extension == "php")) {
            let text = String::from_utf8_lossy(&read_file(&path)?).into_owned();
            if !text.contains("::$") {
                continue;
            }
            let relative: Rc<str> = path.strip_prefix(&self.directory).unwrap_or(&path).to_string_lossy().into();
            let is_own = self.index.own.iter().any(|(_, root)| path.starts_with(root))
                || self.index.listed.iter().any(|(listed, is_own)| *is_own && *listed == path)
                || self.unlisted().contains(&path);
            for (number, line) in text.lines().enumerate() {
                let at = At { file: relative.clone(), line: number as u32 + 1, span: 0..0 };
                for (position, _) in line.match_indices("::$") {
                    let name: String = line[position + 3..].chars().take_while(|character| character.is_alphanumeric() || *character == '_').collect();
                    let before = line[..position].trim_end_matches(|character: char| character.is_alphanumeric() || "_\\".contains(character)).trim_end();
                    if !is_own || before.ends_with('&') {
                        writes.push((None, name, at.clone()));
                    }
                }
            }
            if !is_own {
                continue;
            }
            let Ok((classes, _)) = parser::parse(&path, &self.directory) else {
                continue;
            };
            for class in &classes {
                for method in &class.methods {
                    self.static_writes_in(&class.name, &method.body, &mut writes)?;
                }
            }
        }

        Ok(writes)
    }

    fn static_writes_in(&self, class: &str, body: &[Statement], writes: &mut Vec<StaticWrite>) -> Result<()> {
        let mut statements = vec![];
        for statement in body {
            statement.walk(&mut |inner| statements.push(inner));
        }
        for statement in statements {
            match &statement.kind {
                StatementKind::Unset(values) => values.iter().for_each(|value| self.static_places(class, value, writes)),
                StatementKind::Foreach { array, value, .. } if value.any(&mut |node| matches!(node, Node::Unsupported("reference"))) => {
                    self.static_places(class, array, writes)
                }
                _ => {}
            }
            let mut expressions = vec![];
            for expression in statement.expressions() {
                expression.walk(&mut |inner| expressions.push(inner));
            }
            for expression in expressions {
                match &expression.node {
                    Node::Closure(function) => self.static_writes_in(class, &function.body, writes)?,
                    Node::Unsupported("static property") => writes.push((None, ANY_STATIC_PROPERTY.into(), expression.at.clone())),
                    Node::Assign(left, _) | Node::Compound(_, left, _) | Node::Increment { target: left, .. } => self.static_places(class, left, writes),
                    Node::Function { name, arguments, .. } => {
                        for (position, argument) in arguments.iter().enumerate() {
                            if argument.name.is_some() || is_reference_parameter(name, position) {
                                self.static_places(class, &argument.value, writes);
                            }
                        }
                    }
                    Node::StaticMethod { class: owner, name, arguments } => {
                        let owner = match owner.as_str() {
                            "self" | "static" => class.to_string(),
                            "parent" => self.parent(class).unwrap_or_default(),
                            named => named.to_string(),
                        };
                        match self.method(&owner, name).ok().flatten() {
                            Some(method) => {
                                for (position, argument) in arguments.iter().enumerate() {
                                    let parameter = match &argument.name {
                                        Some(name) => method.parameters.iter().find(|parameter| &parameter.name == name),
                                        None => method.parameters.get(position).or_else(|| method.parameters.last().filter(|parameter| parameter.variadic)),
                                    };
                                    if parameter.is_none_or(|parameter| parameter.by_reference) {
                                        self.static_places(class, &argument.value, writes);
                                    }
                                }
                            }
                            None => self.static_arguments(class, arguments, writes),
                        }
                    }
                    Node::Method { arguments, .. } | Node::Invoke { arguments, .. } | Node::New { arguments, .. } => {
                        self.static_arguments(class, arguments, writes)
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }

    fn static_places(&self, class: &str, place: &Expr, writes: &mut Vec<StaticWrite>) {
        place.walk(&mut |inner| {
            if let Node::StaticProperty { class: owner, name } = &inner.node {
                let owner = match owner.as_str() {
                    "self" | "static" => Some(class.to_string()),
                    "parent" => self.parent(class).ok(),
                    named => Some(named.to_string()),
                };
                writes.push((owner, name.clone(), inner.at.clone()));
            }
        });
    }

    fn static_arguments(&self, class: &str, arguments: &[Argument], writes: &mut Vec<StaticWrite>) {
        for argument in arguments {
            self.static_places(class, &argument.value, writes);
        }
    }

    fn autoloaded(&self, name: &str) -> Option<PathBuf> {
        self.locate(name).map(|(_, path)| path).or_else(|| self.listing().files.get(&name.to_ascii_lowercase()).cloned())
    }

    pub fn path(&self, name: &str) -> Result<Option<PathBuf>> {
        self.autoloaded(name).map_or_else(|| self.outside(name), |path| Ok(Some(path)))
    }

    pub fn own_path(&self, name: &str) -> Result<Option<PathBuf>> {
        Ok(self.path(name)?.filter(|_| self.is_own(name)))
    }

    pub fn lineage(&self, name: &str) -> Result<Vec<Rc<Class>>> {
        let mut result = vec![];
        if let Some(class) = self.find(name)? {
            result.push(class.clone());
            self.visit(
                name,
                || extends_itself(name),
                || {
                    for parent in &class.parents {
                        result.extend(self.lineage(parent)?);
                    }
                    Ok(())
                },
            )?;
        }

        Ok(result)
    }

    pub(crate) fn visit<T>(&self, key: &str, cycle: impl FnOnce() -> Error, walk: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.visiting.borrow().iter().any(|other| other.eq_ignore_ascii_case(key)) {
            return Err(cycle());
        }
        let Some(_nesting) = Nesting::enter() else {
            return Err(Error::Project(format!("The chain of classes or constants at {key} is longer than {MAX_NESTING} levels. Make the chain shorter.")));
        };
        self.visiting.borrow_mut().push(key.to_string());
        let result = walk();
        self.visiting.borrow_mut().pop();

        result
    }

    pub fn resolve(&self, name: &str) -> Result<String> {
        if name.contains('/') {
            return Err(Error::Project(format!("The class name {name} contains forward slashes. Write it with backslashes: {}.", name.replace('/', "\\"))));
        }
        let name = name.strip_prefix('\\').unwrap_or(name);
        if let Some(class) = self.find(name)? {
            return Ok(class.name.clone());
        }
        let workflows = self.workflows()?;
        if let Some(found) = workflows.keys().find(|other| other.eq_ignore_ascii_case(name)) {
            return Ok(found.clone());
        }
        if let Some(path) = self.path(name)?
            && read_file(&path)?.trim_ascii().is_empty()
        {
            let file = path.strip_prefix(&self.directory).unwrap_or(&path).display();
            return Err(Error::Project(format!("The file {file} is empty. Declare the class {name} in it.")));
        }
        Err(Error::absent_class(name, &workflows.keys().map(String::as_str).collect::<Vec<_>>()))
    }

    pub fn exists(&self, name: &str) -> Result<bool> {
        Ok(is_built_in(name) || self.find(name)?.is_some())
    }

    pub fn is_a(&self, name: &str, target: &str) -> Result<bool> {
        if name == target {
            return Ok(true);
        }
        if let Some((_, parent)) = BUILT_IN.iter().find(|(class, _)| *class == name) {
            return self.is_a(parent, target);
        }
        let class = self.find(name)?;
        self.visit(
            name,
            || extends_itself(name),
            || {
                for parent in class.iter().flat_map(|class| &class.parents) {
                    if self.is_a(parent, target)? {
                        return Ok(true);
                    }
                }

                Ok(false)
            },
        )
    }

    pub fn is_throwable(&self, name: &str) -> Result<bool> {
        self.is_a(name, THROWABLE)
    }

    pub fn method(&self, class: &str, name: &str) -> Result<Option<Rc<Function>>> {
        Ok(self.method_table(class)?.get(&name.to_ascii_lowercase()).cloned())
    }

    fn method_table(&self, class: &str) -> Result<MethodTable> {
        if let Some(table) = self.method_tables.borrow().get(class) {
            return Ok(table.clone());
        }
        let mut table: HashMap<String, Rc<Function>> = HashMap::new();
        for class in self.lineage(class)? {
            for method in self.declared_methods(&class)? {
                let resolved = table.entry(method.name.to_ascii_lowercase()).or_insert_with(|| method.clone());
                if resolved.is_abstract && !method.is_abstract {
                    *resolved = method;
                }
            }
        }
        let table = Rc::new(table);
        self.method_tables.borrow_mut().insert(class.into(), table.clone());

        Ok(table)
    }

    fn declared_methods(&self, class: &Class) -> Result<Vec<Rc<Function>>> {
        let mut methods = class.methods.clone();
        for alias in &class.aliases {
            let sources = alias.source.iter().chain(alias.source.is_none().then_some(&class.parents).into_iter().flatten());
            for source in sources {
                if let Some(method) = self.method(source, &alias.method)? {
                    let Visibility { is_public, is_private } =
                        alias.visibility.unwrap_or(Visibility { is_public: method.is_public, is_private: method.is_private });
                    methods.push(Rc::new(Function { name: alias.name.clone(), is_public, is_private, ..(*method).clone() }));
                    break;
                }
            }
        }

        Ok(methods)
    }

    pub fn method_at(&self, at: &At, class: &str, name: &str) -> Result<Rc<Function>> {
        self.method(class, name)?.ok_or_else(|| Error::at(at, format!("The method {class}::{name}() does not exist")))
    }

    pub fn methods(&self, class: &str) -> Result<Vec<Rc<Function>>> {
        let mut result: Vec<Rc<Function>> = vec![];
        let mut names = HashSet::new();
        for method in self.lineage(class)?.iter().map(|class| self.declared_methods(class)).collect::<Result<Vec<_>>>()?.into_iter().flatten() {
            if !method.is_abstract && names.insert(method.name.to_ascii_lowercase()) {
                result.push(method.clone());
            }
        }

        Ok(result)
    }

    pub fn properties(&self, class: &str) -> Result<Vec<Property>> {
        Ok(self.property_table(class)?.values().cloned().collect())
    }

    pub fn property(&self, class: &str, name: &str) -> Result<Option<Property>> {
        Ok(self.property_table(class)?.get(name).cloned())
    }

    fn property_table(&self, class: &str) -> Result<PropertyTable> {
        if let Some(table) = self.property_tables.borrow().get(class) {
            return Ok(table.clone());
        }
        self.lineage(class)?;
        let mut table = IndexMap::new();
        self.collect_properties(class, class, &mut table)?;
        for property in self.created_properties(class)? {
            table.entry(property.name.clone()).or_insert(property);
        }
        let table = Rc::new(table);
        self.property_tables.borrow_mut().insert(class.into(), table.clone());

        Ok(table)
    }

    fn collect_properties(&self, class: &str, scope: &str, result: &mut IndexMap<String, Property>) -> Result<()> {
        let Some(found) = self.find(class)? else {
            return Ok(());
        };
        for property in found.properties.iter().filter(|property| !property.is_static) {
            match result.get(&property.name) {
                Some(other) if other.scope != scope && (other.is_private || property.is_private) => {
                    return Err(Error::at(&property.at, "Unsupported private property with the name of a property of another class of the object"));
                }
                Some(other) if property.has_hook_body && !other.is_hooked => return Err(Error::at(&property.at, "Unsupported property hook")),
                Some(_) => {}
                None => {
                    result.insert(property.name.clone(), Property { scope: scope.into(), ..property.clone() });
                }
            }
        }
        self.visit(
            class,
            || extends_itself(class),
            || {
                for parent in &found.parents {
                    let scope = if self.is_trait(parent)? { scope } else { parent };
                    self.collect_properties(parent, scope, result)?;
                }

                Ok(())
            },
        )
    }

    fn created_properties(&self, class: &str) -> Result<Vec<Property>> {
        let is_magic = self.method(class, "__set")?.is_some() || self.method(class, "__get")?.is_some();
        let is_open = self.find(class)?.is_some_and(|found| found.kind == ClassKind::Class && !found.is_readonly) && !is_magic && self.is_own(class);
        let Some(constructor) = self.method(class, CONSTRUCTOR)?.filter(|_| is_open) else { return Ok(vec![]) };
        let created = |statement: &Statement| match &statement.kind {
            StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) => match &target.node {
                Node::Property { owner, name, .. } if matches!(&owner.node, Node::Variable(owner) if owner == "this") => Some(Property {
                    at: statement.at.clone(),
                    name: name.clone(),
                    scope: class.into(),
                    attributes: vec![],
                    hint: None,
                    doc: None,
                    default: None,
                    is_public: true,
                    is_private: false,
                    is_static: false,
                    is_readonly: false,
                    is_hooked: false,
                    has_hook_body: false,
                }),
                _ => None,
            },
            _ => None,
        };

        Ok(constructor.body.iter().take_while(|statement| !matches!(statement.kind, StatementKind::Return(_))).filter_map(created).collect())
    }

    fn is_trait(&self, class: &str) -> Result<bool> {
        Ok(self.find(class)?.is_some_and(|class| class.kind == ClassKind::Trait))
    }

    pub fn scope(&self, class: &str, function: &Rc<Function>) -> Result<String> {
        Ok(self.declaring(class, function)?.unwrap_or_else(|| class.into()))
    }

    fn declaring(&self, class: &str, function: &Rc<Function>) -> Result<Option<String>> {
        let Some(found) = self.find(class)? else {
            return Ok(None);
        };
        if found.methods.iter().any(|method| Rc::ptr_eq(method, function)) {
            return Ok(Some(class.into()));
        }
        self.visit(
            class,
            || extends_itself(class),
            || {
                for parent in &found.parents {
                    if let Some(owner) = self.declaring(parent, function)? {
                        return Ok(Some(if self.is_trait(parent)? { class.into() } else { owner }));
                    }
                }

                Ok(None)
            },
        )
    }

    pub fn parent(&self, class: &str) -> Result<String> {
        for parent in &self.class(class)?.parents {
            if self.class(parent)?.kind == ClassKind::Class {
                return Ok(parent.clone());
            }
        }

        Err(Error::Project(format!("The class {class} has no parent.")))
    }

    pub fn evaluate(&self, expression: &Expr, class: &str) -> Result<Value> {
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(&expression.at)) };
        Ok(match &expression.node {
            Node::Null => Value::Null,
            Node::Bool(value) => (*value).into(),
            Node::Int(value) => (*value).into(),
            Node::String(value) => value.clone().into(),
            Node::Negate(value) => match self.evaluate(value, class)?.as_i64() {
                Some(value) => value.checked_neg().ok_or_else(|| Error::at(&expression.at, format!("The negation of {value} gives a float in PHP")))?.into(),
                None => return Err(Error::at(&expression.at, NOT_CONSTANT)),
            },
            Node::Binary(operator, left, right) => {
                let (left, right) = (self.evaluate(left, class)?, self.evaluate(right, class)?);
                match (operator, left.as_i64(), right.as_i64()) {
                    (Operator::Add, Some(left), Some(right)) => Some(left.checked_add(right).map_or((left as f64 + right as f64).into(), Value::from)),
                    (Operator::Subtract, Some(left), Some(right)) => Some(left.checked_sub(right).map_or((left as f64 - right as f64).into(), Value::from)),
                    (Operator::Divide, Some(left), Some(right)) if left.checked_rem(right) == Some(0) => left.checked_div(right).map(Value::from),
                    (Operator::Modulo, Some(left), Some(right)) => left.checked_rem(right).map(Value::from),
                    (Operator::Power, Some(left), Some(right)) => u32::try_from(right).ok().and_then(|right| left.checked_pow(right)).map(Value::from),
                    (Operator::BitAnd, Some(left), Some(right)) => Some((left & right).into()),
                    (Operator::BitOr, Some(left), Some(right)) => Some((left | right).into()),
                    (Operator::BitXor, Some(left), Some(right)) => Some((left ^ right).into()),
                    (Operator::ShiftLeft, Some(left), Some(right)) => u32::try_from(right).ok().map(|right| left.checked_shl(right).unwrap_or(0).into()),
                    (Operator::ShiftRight, Some(left), Some(right)) => u32::try_from(right).ok().map(|right| (left >> right.min(63)).into()),
                    (Operator::Multiply, Some(left), Some(right)) => Some(left.checked_mul(right).map_or((left as f64 * right as f64).into(), Value::from)),
                    _ => None,
                }
                .ok_or_else(|| Error::at(&expression.at, NOT_CONSTANT))?
            }
            Node::ClassConstant { class: owner, name } => {
                let owner = if owner == "self" || owner == "static" { class } else { owner };
                if name == "class" { owner.into() } else { self.constant(&expression.at, owner, name)? }
            }
            Node::Array(items) if items.iter().flatten().all(|item| item.key.is_none()) => {
                items.iter().flatten().map(|item| self.evaluate(&item.value, class)).collect::<Result<_>>()?
            }
            Node::Array(items) => {
                let mut fields = serde_json::Map::new();
                for item in items.iter().flatten() {
                    let key = item.key.as_ref().map(|key| self.evaluate(key, class)).transpose()?;
                    let key = match key {
                        Some(Value::String(key)) => key,
                        Some(Value::Number(key)) => key.to_string(),
                        _ => return Err(Error::at(&expression.at, "Unsupported array with implicit and explicit keys")),
                    };
                    fields.insert(key, self.evaluate(&item.value, class)?);
                }
                fields.into()
            }
            _ => return Err(Error::at(&expression.at, NOT_CONSTANT)),
        })
    }

    pub fn cases(&self, class: &str) -> Result<Vec<Value>> {
        let mut cases = vec![];
        for constant in self.class(class)?.constants.iter().filter(|constant| constant.is_case) {
            cases.push(self.case(constant, class)?);
        }

        Ok(cases)
    }

    fn case(&self, constant: &Constant, class: &str) -> Result<Value> {
        Ok(match &constant.value {
            Some(value) => serde_json::json!({ "name": constant.name, "value": self.evaluate(value, class)? }),
            None => serde_json::json!({ "name": constant.name }),
        })
    }

    pub fn is_case(&self, class: &str, name: &str) -> Result<bool> {
        Ok(self
            .find(class)?
            .is_some_and(|found| found.kind == ClassKind::Enum && found.constants.iter().any(|constant| constant.is_case && constant.name == name)))
    }

    pub fn text(&self, expression: &Expr, class: &str) -> Result<String> {
        match self.evaluate(expression, class)? {
            Value::String(value) => Ok(value),
            _ => Err(Error::at(&expression.at, "The expression is not a constant string")),
        }
    }

    fn constant(&self, at: &At, class: &str, name: &str) -> Result<Value> {
        let lineage = self.lineage(class)?;
        let constant = lineage.iter().flat_map(|class| class.constants.iter().map(move |constant| (class, constant)));
        match constant.into_iter().find(|(_, constant)| constant.name == name) {
            Some((owner, constant)) if constant.is_case => self.case(constant, &owner.name),
            Some((owner, Constant { value: Some(value), hint, .. })) => {
                let key = format!("{}::{name}", owner.name);
                let result = self.visit(&key, || Error::at(at, format!("The constant {key} refers to itself")), || self.evaluate(value, &owner.name))?;
                match hint.as_ref().is_none_or(|hint| holds(hint, &result)) {
                    true => Ok(result),
                    false => Err(Error::at(at, format!("Unsupported value of the typed constant {key} that does not fit its type"))),
                }
            }
            Some((_, Constant { value: None, .. })) => Ok(name.into()),
            None => Err(Error::at(at, format!("The constant {class}::{name} does not exist"))),
        }
    }

    pub fn has_no_activity(&self, at: &At, class: &str, method: &str) -> Result<bool> {
        let lineage = self.lineage(class)?;
        if lineage.is_empty() {
            let reason = format!("Unsupported activity stub of the class {class}, which has no source in the project");
            return Err(Error::refused(at, reason, &INSTALL));
        }
        for parent in lineage.iter().flat_map(|class| &class.parents) {
            if self.find(parent)?.is_none() {
                return Ok(false);
            }
        }
        let attributes = ["Temporal\\Activity\\LocalActivityInterface", "Temporal\\Activity\\ActivityInterface"];
        let is_activity = attributes.iter().any(|name| attribute(lineage.iter().map(|class| &class.attributes), name).is_some());

        Ok(!is_activity || self.method(class, method)?.is_none_or(|found| found.name != method || found.is_static || !found.is_public))
    }

    pub fn activity(&self, at: &At, class: &str, method: &str) -> Result<(String, Rc<Function>, bool)> {
        let lineage = self.lineage(class)?;
        let local = attribute(lineage.iter().map(|class| &class.attributes), "Temporal\\Activity\\LocalActivityInterface");
        let interface = local
            .or_else(|| attribute(lineage.iter().map(|class| &class.attributes), "Temporal\\Activity\\ActivityInterface"))
            .ok_or_else(|| Error::at(at, format!("The class {class} is not an activity")))?;
        let function = self.method(class, method)?.ok_or_else(|| Error::at(at, format!("The activity {class}::{method}() does not exist")))?;
        let declared = lineage.iter().flat_map(|class| &class.methods).filter(|other| other.name.eq_ignore_ascii_case(method));
        let name = match attribute(declared.map(|method| &method.attributes), "Temporal\\Activity\\ActivityMethod") {
            Some(attribute) => self.attribute_text(attribute, "name", class)?,
            None => None,
        };
        let prefix = self.attribute_text(interface, "prefix", class)?.unwrap_or_default();

        Ok((format!("{prefix}{}", name.unwrap_or_else(|| method.into())), function, local.is_some()))
    }

    pub fn nexus_operation(&self, class: &str, method: &str) -> Result<Option<(String, Option<Hint>)>> {
        let lineage = self.lineage(class)?;
        let Some(function) = self.method(class, method)?.filter(|function| function.name == method) else {
            return Ok(None);
        };
        let declared = lineage.iter().flat_map(|class| &class.methods).filter(|other| other.name.eq_ignore_ascii_case(method));
        let Some(operation) = attribute(declared.map(|method| &method.attributes), "Temporal\\Nexus\\Attribute\\Operation") else {
            return Ok(None);
        };
        let name = self.attribute_text(operation, "name", class)?.filter(|name| !name.is_empty());

        Ok(Some((name.unwrap_or_else(|| function.name.clone()), function.result.clone())))
    }

    pub fn nexus_service(&self, at: &At, class: &str) -> Result<String> {
        let contract = self.find(class)?.filter(|contract| contract.kind == ClassKind::Interface);
        let Some(service) = contract.as_ref().and_then(|contract| attribute([&contract.attributes], "Temporal\\Nexus\\Attribute\\Service")) else {
            return Err(Error::at(at, format!("The class {class} is not an interface with the attribute #[Service]")));
        };

        Ok(self.attribute_text(service, "name", class)?.filter(|name| !name.is_empty()).unwrap_or_else(|| short_name(class).into()))
    }

    fn attribute_text(&self, attribute: &Attribute, name: &str, class: &str) -> Result<Option<String>> {
        let argument = attribute.arguments.iter().enumerate().find(|(index, argument)| match &argument.name {
            Some(other) => other == name,
            None => *index == 0,
        });

        argument.map(|(_, argument)| self.text(&argument.value, class)).transpose()
    }

    pub fn lacks_the_sdk_for(&self, class: &str) -> Result<bool> {
        Ok(class.starts_with("Temporal\\") && !self.exists(WORKFLOW_INTERFACE)?)
    }

    pub fn has_no_source(&self, class: &str) -> Result<bool> {
        Ok(!is_built_in(class) && !is_php_class(class) && self.find(class)?.is_none() && !self.lacks_the_sdk_for(class)?)
    }

    pub fn concrete(&self, class: &str) -> Result<()> {
        self.declared_once(class)?;
        let Some(found) = self.find(class)? else {
            return Ok(());
        };
        let (kind, action) = match found.kind {
            ClassKind::Interface => ("an interface", "implements it"),
            ClassKind::Trait => ("a trait", "uses it"),
            ClassKind::Enum => ("an enum", "has the attribute #[WorkflowInterface]"),
            ClassKind::Class if found.is_abstract => ("abstract", "extends it"),
            ClassKind::Class => return Ok(()),
        };
        let mut message = format!("The class {class} is {kind}. Give a concrete class that {action}.");
        let names: Vec<String> = self
            .workflows()
            .unwrap_or_default()
            .into_keys()
            .filter(|name| self.lineage(name).is_ok_and(|lineage| lineage.iter().any(|other| other.name == found.name)))
            .collect();
        if (1..=6).contains(&names.len()) {
            message.push_str(&format!(" Concrete classes: {}.", names.join(", ")));
        }

        Err(Error::Project(message))
    }

    pub fn workflow(&self, class: &str) -> Result<Workflow> {
        accept_sdk(self)?;
        let lineage = self.lineage(class)?;
        if lineage.is_empty() {
            return Err(Error::Project(format!("The class {class} has no source in the project. {}", INSTALL.text())));
        }
        accept_loadable(self, &lineage)?;
        let missing = |reason: &str| Error::Project(format!("The class {class} has no {reason}."));
        let interface = lineage
            .iter()
            .find(|class| attribute([&class.attributes], "Temporal\\Workflow\\WorkflowInterface").is_some())
            .ok_or_else(|| missing("workflow interface. Give a class with the attribute #[Temporal\\Workflow\\WorkflowInterface]"))?;
        let mut workflow = Workflow {
            name: String::new(),
            handler: String::new(),
            result: None,
            signals: vec![],
            updates: vec![],
            validators: vec![],
            queries: vec![],
            abandoned: vec![],
        };
        let methods = || lineage.iter().flat_map(|class| &class.methods);
        let declaration = |name: &str| methods().find(|method| method.name.eq_ignore_ascii_case(name));
        let mut handlers: Vec<String> = vec![];
        let mut skipped = None;
        for method in methods() {
            let named = |kind: &str, argument: &str| -> Result<Option<Option<String>>> {
                attribute([&method.attributes], kind).map(|attribute| self.attribute_text(attribute, argument, class)).transpose()
            };
            let message = |name: Option<String>| (name.unwrap_or_else(|| method.name.clone()), method.name.clone());
            if let Some(name) = named("Temporal\\Workflow\\WorkflowMethod", "name")? {
                let declared = declaration(&method.name).unwrap_or(method);
                if declared.is_static || !declared.is_public {
                    skipped.get_or_insert((declared.name.clone(), if declared.is_static { "static" } else { "not public" }));
                } else {
                    if !handlers.iter().any(|handler| handler.eq_ignore_ascii_case(&declared.name)) {
                        handlers.push(declared.name.clone());
                    }
                    workflow.name = name.unwrap_or_else(|| short_name(&interface.name).into());
                    workflow.handler = method.name.clone();
                    workflow.result = match named("Temporal\\Workflow\\ReturnType", "name")?.flatten() {
                        Some(name) => Some(Hint::Name(name)),
                        None => method.result.clone(),
                    };
                }
            }
            if let Some(name) = named("Temporal\\Workflow\\SignalMethod", "name")? {
                workflow.signals.push(message(name));
                workflow.abandoned.extend(abandons(method, "SignalMethod").then(|| ("signal", workflow.signals[workflow.signals.len() - 1].0.clone())));
            }
            if let Some(name) = named("Temporal\\Workflow\\UpdateMethod", "name")? {
                workflow.updates.push(message(name));
                workflow.abandoned.extend(abandons(method, "UpdateMethod").then(|| ("update", workflow.updates[workflow.updates.len() - 1].0.clone())));
            }
            if let Some(name) = named("Temporal\\Workflow\\UpdateValidatorMethod", "forUpdate")? {
                workflow.validators.push(message(name));
            }
            if let Some(name) = named("Temporal\\Workflow\\QueryMethod", "name")? {
                workflow.queries.push(message(name));
            }
        }
        if handlers.len() > 1 {
            return Err(Error::Project(format!(
                "The class {class} has #[WorkflowMethod] on {} methods: {}. The SDK accepts one workflow method in a class. Keep #[WorkflowMethod] on one method.",
                handlers.len(),
                handlers.join(", ")
            )));
        }
        if workflow.handler.is_empty()
            && let Some((name, reason)) = skipped
        {
            return Err(Error::Project(format!(
                "The SDK cannot start the class {class}, because the workflow method {name} is {reason}. Make {name} a public method that is not static."
            )));
        }
        if workflow.handler.is_empty() {
            return Err(missing("workflow method. Give a class with a method that has the attribute #[Temporal\\Workflow\\WorkflowMethod]"));
        }

        Ok(workflow)
    }

    fn owner_class(&self, class: &str, owner: &Expr) -> Result<Option<String>> {
        Ok(match &owner.node {
            Node::Variable(name) if name == "this" => Some(class.into()),
            Node::Property { owner, name, .. } => match self.owner_class(class, owner)? {
                Some(class) => match self.property(&class, name)?.and_then(|property| property.hint) {
                    Some(Hint::Name(name)) if self.find(&name)?.is_some() => Some(name),
                    _ => None,
                },
                None => None,
            },
            _ => None,
        })
    }

    pub fn registrations(&self, class: &str) -> Result<Vec<Registration>> {
        let mut found = vec![];
        let lineage = self.lineage(class)?;
        for (owner, method) in lineage.iter().flat_map(|owner| owner.methods.iter().map(move |method| (owner, method))) {
            let scope = if owner.kind == ClassKind::Trait { class } else { &owner.name };
            calls(&method.body, &mut |name, arguments| {
                let Some((kind, is_dynamic)) = registration(name) else { return };
                let name = argument(arguments, 0, if kind == "query" { "queryType" } else { "name" }).filter(|_| !is_dynamic);
                let handler = argument(arguments, usize::from(!is_dynamic), "handler");
                found.push((kind, is_dynamic, name.and_then(|name| self.text(name, scope).ok()), handler.cloned()));
            });
        }
        let mut registrations = vec![];
        for (number, (kind, is_dynamic, name, handler)) in found.into_iter().enumerate() {
            let handler = match handler.as_ref().and_then(prelude::from_callable) {
                Some(Node::Closure(function)) => Some(Rc::new(Function { name: format!("{kind}_{number}"), ..Function::clone(&function) })),
                Some(Node::MethodReference { owner, name }) => match self.owner_class(class, &owner)? {
                    Some(owner) => self.method(&owner, &name)?,
                    None => None,
                },
                _ => None,
            };
            registrations.push(Registration { kind, name, is_dynamic, handler });
        }

        Ok(registrations)
    }
}

pub struct Workflow {
    pub name: String,
    pub handler: String,
    pub result: Option<Hint>,
    pub signals: Vec<(String, String)>,
    pub updates: Vec<(String, String)>,
    pub validators: Vec<(String, String)>,
    pub queries: Vec<(String, String)>,
    pub abandoned: Vec<(&'static str, String)>,
}

impl Workflow {
    fn declared(&self, kind: &str) -> &[(String, String)] {
        match kind {
            "signal" => &self.signals,
            "update" => &self.updates,
            _ => &self.queries,
        }
    }

    pub fn messages<'a>(&'a self, registrations: &'a [Registration], kind: &str, given: impl IntoIterator<Item = &'a String>) -> Vec<&'a str> {
        let registered = || registrations.iter().filter(|registration| registration.kind == kind);
        let takes_each = registered().any(|registration| registration.name.is_none());
        let mut names: Vec<&str> = self.declared(kind).iter().map(|(name, _)| name.as_str()).collect();
        for name in registered().filter_map(|registration| registration.name.as_ref()).chain(given.into_iter().filter(|_| takes_each)) {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }

        names
    }
}

pub struct Registration {
    pub kind: &'static str,
    pub name: Option<String>,
    pub is_dynamic: bool,
    pub handler: Option<Rc<Function>>,
}

fn abandons(method: &Function, kind: &str) -> bool {
    let attribute = attribute([&method.attributes], &format!("Temporal\\Workflow\\{kind}"));
    let policy = attribute.and_then(|attribute| argument(&attribute.arguments, 1, "unfinishedPolicy"));

    policy.is_some_and(|policy| matches!(&policy.node, Node::ClassConstant { name, .. } if name == "Abandon"))
}

pub fn is_dynamic_start(method: &Function) -> bool {
    let attribute = attribute([&method.attributes], WORKFLOW_METHOD);

    attribute.is_some_and(|attribute| argument(&attribute.arguments, 1, "dynamic").is_some_and(|dynamic| matches!(dynamic.node, Node::Bool(true))))
}

pub fn registration(method: &str) -> Option<(&'static str, bool)> {
    Some(match method {
        "registerSignal" => ("signal", false),
        "registerUpdate" => ("update", false),
        "registerQuery" => ("query", false),
        "registerDynamicSignal" => ("signal", true),
        "registerDynamicUpdate" => ("update", true),
        "registerDynamicQuery" => ("query", true),
        _ => return None,
    })
}

fn calls<'e>(body: &'e [Statement], visit: &mut dyn FnMut(&'e str, &'e [Argument])) {
    let mut parts = vec![];
    for statement in body {
        statement.walk(&mut |statement| statement.expressions().into_iter().for_each(|expression| expression.walk(&mut |part| parts.push(part))));
    }
    for part in parts {
        match &part.node {
            Node::StaticMethod { name, arguments, .. } | Node::Method { name, arguments, .. } => visit(name, arguments),
            Node::Closure(function) => calls(&function.body, visit),
            _ => {}
        }
    }
}

fn readable(class: Option<Rc<Class>>) -> Result<Option<Rc<Class>>> {
    match class.as_ref().and_then(|class| class.invalid.as_ref()) {
        Some(at) => Err(Error::at(at, format!("Unsupported {}", parser::NOT_UTF8))),
        None => Ok(class),
    }
}

pub(crate) fn extends_itself(class: &str) -> Error {
    Error::Project(format!("The class {class} extends itself. Remove the cycle from the parents of the class."))
}

fn built_in_function(name: &str) -> Option<(&'static str, &'static str)> {
    static NAMES: std::sync::OnceLock<HashMap<&str, (&str, &str)>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        include_str!("functions.txt")
            .lines()
            .filter_map(|line| {
                let (signature, references) = line.split_once(" &").unwrap_or((line, ""));
                let (name, result) = signature.split_once(' ')?;
                Some((name, (result, references)))
            })
            .collect()
    });
    names.get(name.to_ascii_lowercase().as_str()).copied()
}

pub fn is_built_in_function(name: &str) -> bool {
    built_in_function(name).is_some()
}

pub fn has_reference_parameter(name: &str) -> bool {
    built_in_function(name).is_none_or(|(_, references)| !references.is_empty())
}

pub fn is_reference_parameter(name: &str, position: usize) -> bool {
    built_in_function(name).is_none_or(|(_, references)| {
        references.split(',').filter(|reference| !reference.is_empty()).any(|reference| match reference.strip_suffix('+') {
            Some(first) => first.parse().is_ok_and(|first: usize| position >= first),
            None => reference.parse() == Ok(position),
        })
    })
}

pub fn built_in_result(name: &str) -> Option<&'static str> {
    built_in_function(name).map(|(result, _)| result)
}

fn php_class(name: &str) -> Option<&'static str> {
    static NAMES: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| include_str!("classes.txt").lines().map(|line| line.split_once(' ').unwrap_or((line, ""))).collect());

    names.get(name.to_ascii_lowercase().as_str()).copied()
}

pub fn is_php_class(name: &str) -> bool {
    php_class(name).is_some()
}

pub fn is_php_data(name: &str) -> bool {
    php_class(name) == Some("")
}

pub fn is_built_in(name: &str) -> bool {
    matches!(name, "Stringable" | "Countable" | "Traversable" | "ArrayAccess" | "JsonSerializable" | "UnitEnum" | "DateTimeInterface")
        || BUILT_IN.iter().any(|(class, _)| *class == name)
}

pub fn attribute<'a>(lists: impl IntoIterator<Item = &'a Vec<Attribute>>, name: &str) -> Option<&'a Attribute> {
    lists.into_iter().flatten().find(|attribute| attribute.name == name)
}

fn read(path: &Path) -> Result<Value> {
    let error = |reason: String| Error::Project(format!("Unable to read {}: {reason}.", path.display()));
    let content = std::fs::read(path).map_err(|reason| error(reason.to_string()))?;

    serde_json::from_slice(&content).map_err(|reason| {
        nested_json(&reason, &format!("The file {}", path.display())).unwrap_or_else(|| {
            Error::Project(format!("The file {} is not valid JSON at line {}, column {}. Correct the JSON.", path.display(), reason.line(), reason.column()))
        })
    })
}

fn listing(listed: &[(PathBuf, bool)], directory: &Path) -> Listing {
    let mut listing = Listing::default();
    for (path, is_own) in listed {
        let Ok((classes, functions)) = parser::parse(path, directory) else {
            continue;
        };
        listing.functions.extend(functions);
        for class in classes {
            let key = class.name.to_ascii_lowercase();
            if *is_own {
                listing.own.insert(key.clone());
            }
            listing.files.entry(key).or_insert_with(|| path.clone());
        }
    }

    listing
}

fn list(autoload: &Value, directory: &Path, is_own: bool, files: &mut Vec<(PathBuf, bool)>) {
    for path in ["classmap", "files"].iter().flat_map(|key| autoload[key].as_array().into_iter().flatten()).filter_map(Value::as_str) {
        scan(&directory.join(path), is_own, files);
    }
}

fn scan(path: &Path, is_own: bool, files: &mut Vec<(PathBuf, bool)>) {
    let found = walk(path).unwrap_or_default().into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "php" || extension == "inc"));
    files.extend(found.map(|path| (path, is_own)));
}

const ANY_STATIC_PROPERTY: &str = "*";

pub(crate) fn walk(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = vec![];
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path)? {
                let entry = entry?;
                if !entry.file_type()?.is_symlink() {
                    pending.push(entry.path());
                }
            }
        } else if path.is_file() {
            files.push(path);
        }
    }
    files.sort();

    Ok(files)
}

fn collect(autoload: &Value, directory: &Path, roots: &mut Vec<(String, PathBuf)>) {
    for (prefix, paths) in autoload["psr-4"].as_object().into_iter().flatten() {
        let paths = paths.as_array().cloned().unwrap_or_else(|| vec![paths.clone()]);
        roots.extend(paths.iter().filter_map(Value::as_str).map(|path| (prefix.clone(), directory.join(path))));
    }
}

fn holds(hint: &Hint, value: &Value) -> bool {
    match hint {
        Hint::Name(name) => match name.as_str() {
            "mixed" => true,
            "int" => value.is_i64(),
            "float" => value.is_number(),
            "string" => value.is_string(),
            "bool" => value.is_boolean(),
            "true" => value == &Value::Bool(true),
            "false" => value == &Value::Bool(false),
            "null" => value.is_null(),
            "array" => value.is_array() || value.is_object(),
            _ => false,
        },
        Hint::Nullable(inner) => value.is_null() || holds(inner, value),
        Hint::Union(members) => members.iter().any(|member| holds(member, value)),
        Hint::Object | Hint::Generic(..) | Hint::Shape(_) | Hint::Other => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_types_do_not_load_listed_files() {
        let project = Project::open(Path::new("tests/php/audit")).unwrap();
        for name in [
            "Throwable",
            "Exception",
            "Error",
            "Stringable",
            "Countable",
            "Traversable",
            "Iterator",
            "IteratorAggregate",
            "ArrayAccess",
            "JsonSerializable",
            "UnitEnum",
            "BackedEnum",
            "DateTimeInterface",
        ] {
            project.find(name).unwrap();
            project.is_own(name);
        }
        assert!(project.index.listing.get().is_none());
    }

    #[test]
    fn projects_of_one_index_read_the_listed_files_once() {
        let project = Project::open(Path::new("tests/php/audit")).unwrap();
        Project::from_index(project.index()).is_own("Example\\Unknown");
        assert!(project.index.listing.get().is_some());
    }

    #[test]
    fn a_listed_class_is_found_by_a_name_in_another_case() {
        let directory = crate::children::directory("project").unwrap();
        std::fs::create_dir_all(directory.join("lib")).unwrap();
        std::fs::write(directory.join("composer.json"), r#"{"autoload": {"classmap": ["lib"]}}"#).unwrap();
        std::fs::write(directory.join("lib/Listed.php"), "<?php\nnamespace Example;\nfinal class Listed {}\n").unwrap();
        let project = Project::open(&directory).unwrap();
        let found = (project.find("example\\LISTED").unwrap().map(|class| class.name.clone()), project.is_own("EXAMPLE\\listed"));
        crate::children::remove(&directory);

        assert_eq!(found, (Some("Example\\Listed".to_string()), true));
    }

    fn lookup_after(change: impl Fn(&Path), first: &str) -> (bool, bool) {
        let directory = crate::children::directory("lookup").unwrap();
        std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\": ""}}}"#).unwrap();
        std::fs::write(directory.join("Known.php"), "<?php\nnamespace App;\nfinal class Known {}\n").unwrap();
        let project = Project::open(&directory).unwrap();
        let before = project.path(first).unwrap().is_some();
        change(&directory);
        let after = project.path(first).unwrap().is_some();
        crate::children::remove(&directory);

        (before, after)
    }

    #[test]
    fn lookup_of_a_class_asks_the_disk_once() {
        assert_eq!(lookup_after(|directory| std::fs::remove_file(directory.join("Known.php")).unwrap(), "App\\Known"), (true, true));
    }

    #[test]
    fn class_outside_the_autoload_is_known_after_the_first_lookup() {
        let directory = crate::children::directory("lookup-outside").unwrap();
        std::fs::create_dir(directory.join("steps")).unwrap();
        std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#).unwrap();
        std::fs::write(directory.join("steps/all.php"), "<?php\nnamespace Steps;\nfinal class Known {}\n").unwrap();
        let project = Project::open(&directory).unwrap();
        let before = project.path("Steps\\Known").unwrap();
        std::fs::remove_file(directory.join("steps/all.php")).unwrap();
        let after = project.path("Steps\\Known").unwrap();
        crate::children::remove(&directory);

        assert_eq!(before, Some(directory.join("steps/all.php")));
        assert_eq!(after, before);
    }

    #[test]
    fn lookup_of_a_missing_class_asks_the_disk_once() {
        assert_eq!(lookup_after(|directory| std::fs::write(directory.join("Late.php"), "<?php").unwrap(), "App\\Late"), (false, false));
    }

    #[test]
    fn built_in_parents() {
        let project = Project::open(Path::new("tests/php/audit")).unwrap();
        let pairs = [
            ("Exception", "Stringable"),
            ("Error", "Stringable"),
            ("Iterator", "Traversable"),
            ("IteratorAggregate", "Traversable"),
            ("BackedEnum", "UnitEnum"),
            ("UnitEnum", "BackedEnum"),
        ];
        assert_eq!(pairs.map(|(class, parent)| project.is_a(class, parent).unwrap()), [true, true, true, true, true, false]);
    }
}

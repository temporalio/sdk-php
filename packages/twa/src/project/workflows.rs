use super::attributes::attribute;
use super::files::walk;
use super::short_name::short_name;
use super::{Project, WORKFLOW_INTERFACE, Workflows};
use crate::ast::ClassKind;
use crate::error::{Error, Result, read_file};
use crate::parser;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

const WORKFLOW_NAMESPACE: &[u8] = b"Temporal\\Workflow";

impl Project {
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

    pub(crate) fn declared_once(&self, class: &str) -> Result<()> {
        let workflows = self.index.workflows.get_or_init(|| Self::from_index(self.index()).read_workflows());
        let refused = workflows.iter().flatten().find_map(|(name, (_, error))| error.as_ref().filter(|_| name.eq_ignore_ascii_case(class)));

        refused.map_or(Ok(()), |error| Err(error.clone()))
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
}

use super::body::{Body, Receiver, Unit};
use super::file::parse;
use super::{CONSTRUCTOR, HANDLERS, WORKFLOW_METHOD};
use crate::error::{Error, Result};
use crate::lint::body::Parsed;
use crate::lint::file::parse_text;
use crate::project::{Project, extends_itself};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub(super) type Target = (Option<String>, Rc<Body>);

pub(super) struct Index<'a> {
    pub(super) project: &'a Project,
    pub(super) directory: &'a Path,
    pub(super) units: HashMap<String, Option<Rc<Unit>>>,
    pub(super) members: HashMap<String, Option<Rc<Unit>>>,
    pub(super) functions: HashMap<String, Rc<Body>>,
    pub(super) parsed: HashSet<PathBuf>,
}
impl Index<'_> {
    pub(super) fn read_function_files(&mut self) -> Result<()> {
        let path = self.directory.join("composer.json");
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path)?).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", path.display())))?;
        for section in ["autoload", "autoload-dev"] {
            for file in manifest[section]["files"].as_array().into_iter().flatten().filter_map(|file| file.as_str()) {
                self.read(&self.directory.join(file))?;
            }
        }

        Ok(())
    }

    pub(super) fn read(&mut self, path: &Path) -> Result<()> {
        if !self.parsed.insert(path.to_path_buf()) {
            return Ok(());
        }
        let shown = path.strip_prefix(self.directory).unwrap_or(path).display().to_string();
        let parsed = parse(&self.project.index(), path, &shown)?;
        for unit in parsed.units {
            self.units.insert(unit.name.to_ascii_lowercase(), Some(Rc::new(unit)));
        }
        for function in parsed.functions {
            self.functions.insert(function.name.to_ascii_lowercase(), Rc::new(function));
        }

        Ok(())
    }

    pub(super) fn unit(&mut self, name: &str) -> Result<Option<Rc<Unit>>> {
        let key = name.to_ascii_lowercase();
        if !self.units.contains_key(&key)
            && let Some(path) = self.project.own_path(name)?
        {
            self.read(&path)?;
        }

        Ok(self.units.entry(key).or_insert(None).clone())
    }

    pub(super) fn member(&mut self, name: &str) -> Result<Option<Rc<Unit>>> {
        if let Some(unit) = self.unit(name)? {
            return Ok(Some(unit));
        }
        let key = name.to_ascii_lowercase();
        if !self.members.contains_key(&key) {
            let parsed = match (self.project.path(name)?, self.project.own_source(name)) {
                (Some(path), _) => parse(&self.project.index(), &path, &path.strip_prefix(self.directory).unwrap_or(&path).display().to_string())?,
                (None, Some(source)) => parse_text(&self.project.index(), source.text.into(), &source.path.display().to_string())?,
                _ => Parsed::default(),
            };
            for unit in parsed.units {
                self.members.insert(unit.name.to_ascii_lowercase(), Some(Rc::new(unit)));
            }
        }

        Ok(self.members.entry(key).or_insert(None).clone())
    }

    pub(super) fn lineage(&mut self, name: &str) -> Result<Vec<Rc<Unit>>> {
        self.ancestors(name, Self::unit)
    }

    pub(super) fn ancestors(&mut self, name: &str, find: fn(&mut Self, &str) -> Result<Option<Rc<Unit>>>) -> Result<Vec<Rc<Unit>>> {
        let mut result: Vec<Rc<Unit>> = vec![];
        let mut queue = VecDeque::from([name.to_string()]);
        while let Some(name) = queue.pop_front() {
            if let Some(unit) = find(self, &name)?.filter(|unit| !result.iter().any(|other| Rc::ptr_eq(other, unit))) {
                queue.extend(unit.traits.iter().chain(&unit.parent).chain(&unit.interfaces).cloned());
                result.push(unit);
            }
        }

        Ok(result)
    }

    pub(super) fn roots(&mut self, workflow: &str) -> Result<Vec<Rc<Body>>> {
        if self.unit(workflow)?.is_none() {
            return Err(Error::Project(format!("The class {workflow} does not exist.")));
        }
        let mut names = vec![CONSTRUCTOR.to_string()];
        let mut seen = HashSet::from([CONSTRUCTOR.to_ascii_lowercase()]);
        let mut has_workflow_method = false;
        for unit in self.ancestors(workflow, Self::member)? {
            for method in &unit.methods {
                let handler = method.attributes.iter().filter(|attribute| HANDLERS.contains(&attribute.as_str()));
                let handler: Vec<_> = handler.collect();
                has_workflow_method |= handler.iter().any(|attribute| *attribute == WORKFLOW_METHOD);
                if !handler.is_empty() && seen.insert(method.method.to_ascii_lowercase()) {
                    names.push(method.method.clone());
                }
            }
        }
        if !has_workflow_method {
            return Err(Error::Project(format!(
                "The class {workflow} has no workflow method. Give a class with a method that has the attribute #[Temporal\\Workflow\\WorkflowMethod]."
            )));
        }
        let mut roots = vec![];
        for name in names {
            roots.extend(self.resolve(workflow, &name)?);
        }

        Ok(roots)
    }

    pub(super) fn resolve(&mut self, class: &str, method: &str) -> Result<Option<Rc<Body>>> {
        let project = self.project;
        project.visit(class, || extends_itself(class), || self.declared(class, method))
    }

    pub(super) fn declared(&mut self, class: &str, method: &str) -> Result<Option<Rc<Body>>> {
        match self.unit(class)? {
            Some(unit) => self.resolve_in(&unit, method),
            None => Ok(None),
        }
    }

    pub(super) fn inherited(&mut self, class: &str, method: &str) -> Result<Option<Rc<Body>>> {
        let project = self.project;
        project.visit(
            class,
            || extends_itself(class),
            || match self.member(class)? {
                Some(member) => self.resolve_in(&member, method),
                None => Ok(None),
            },
        )
    }

    pub(super) fn resolve_in(&mut self, unit: &Unit, method: &str) -> Result<Option<Rc<Body>>> {
        if let Some(body) = unit.concrete.get(&method.to_ascii_lowercase()) {
            return Ok(Some(body.clone()));
        }
        let adaptation = unit.adaptations.get(&method.to_ascii_lowercase());
        let original = adaptation.map_or(method, |(_, name)| name.as_str());
        let preferred = adaptation.and_then(|(class, _)| class.as_ref()).or_else(|| unit.adaptations.get(&original.to_ascii_lowercase())?.0.as_ref());
        for name in &unit.traits {
            if preferred.is_some_and(|class| !class.eq_ignore_ascii_case(name)) {
                continue;
            }
            if let Some(mut body) = self.inherited(name, original)? {
                Rc::make_mut(&mut body).owner = Some(unit.name.clone());
                return Ok(Some(body));
            }
        }
        if let Some(parent) = &unit.parent {
            return self.inherited(parent, method);
        }

        Ok(None)
    }

    pub(super) fn property(&mut self, class: &str, name: &str) -> Result<Option<Option<String>>> {
        Ok(self.lineage(class)?.iter().find_map(|unit| unit.properties.get(name).cloned()))
    }

    pub(super) fn target(&mut self, receiver: Option<&str>, owner: Option<&str>, kind: &Receiver, method: &str) -> Result<Option<(Option<String>, Rc<Body>)>> {
        let class = match (kind, receiver) {
            (Receiver::This | Receiver::Self_, Some(receiver)) => {
                if let Some(owner) = owner
                    && !method.starts_with('$')
                {
                    let target = self.resolve(owner, method)?;
                    if matches!(kind, Receiver::Self_)
                        || owner == receiver
                        || target.as_ref().is_some_and(|body| body.is_private && body.owner.as_deref() == Some(owner))
                    {
                        return Ok(target.map(|body| (Some(receiver.to_string()), body)));
                    }
                }
                receiver.to_string()
            }
            (Receiver::Static, Some(receiver)) => receiver.to_string(),
            (Receiver::Class(class), _) => class.clone(),
            (Receiver::Property(property), Some(receiver)) => match self.property(receiver, property)?.flatten() {
                Some(class) => class,
                None => return Ok(None),
            },
            (Receiver::Parent, _) => {
                let parent = match owner {
                    Some(owner) => self.unit(owner)?.and_then(|unit| unit.parent.clone()),
                    None => None,
                };
                let Some(parent) = parent else {
                    return Ok(None);
                };
                let Some(member) = self.member(&parent)? else {
                    return Ok(None);
                };
                return Ok(self.resolve_in(&member, method)?.map(|body| (receiver.map(str::to_string), body)));
            }
            _ => return Ok(None),
        };

        let method = match method.strip_prefix('$') {
            Some(property) if !property.ends_with("()") && self.property(&class, property)?.is_none() => "__get",
            _ => method,
        };
        Ok(self.resolve(&class, method)?.map(|body| (Some(class), body)))
    }
}

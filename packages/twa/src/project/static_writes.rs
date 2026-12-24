use super::files::walk;
use super::php_functions::is_reference_parameter;
use super::{Project, StaticWrite};
use crate::ast::{Argument, At, Expr, Kind as StatementKind, Node, Statement};
use crate::error::{Error, Result, read_file};
use crate::parser;
use std::collections::BTreeSet;
use std::rc::Rc;

const ANY_STATIC_PROPERTY: &str = "*";

impl Project {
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
}

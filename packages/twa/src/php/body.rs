use super::callees::Callees;
use super::classes::Classes;
use super::defaults::{DefaultValue, FoundDefault};
use super::flow::incomplete_matches;
use super::functions::Name;
use super::implicit::Uses;
use super::reason::ANY_CALLABLE;
use super::scope::Scope;
use super::site::{Given, Site};
use super::static_access::{Access, Accesses};
use super::written::Arguments;
use crate::flow::Tree;
use crate::graph::FunctionId;
use foldhash::HashSet;
use mago_analyzer::analysis_result::AnalysisResult;
use mago_analyzer::artifacts::AnalysisArtifacts;
use mago_codex::get_anonymous_class_name;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::union::TUnion;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{
    Expression, Foreach, ForeachTarget, FunctionLikeParameter, FunctionLikeParameterList, Node,
    Pipe,
};
use mago_word::{Word, ascii_lowercase_word, empty_word, word};

pub struct Body<'c, 'arena> {
    pub(super) classes: Classes<'c>,
    pub(super) names: &'c ResolvedNames<'arena>,
    pub(super) uses: Uses,
    pub(super) is_strict: bool,
    pub(super) incomplete_matches: HashSet<Span>,
    artifacts: &'c AnalysisArtifacts,
    file: &'c File,
    inside: Vec<Word>,
    scopes: Vec<Scope<'arena>>,
    sites: Vec<Site>,
    defaults: Vec<FoundDefault>,
    trees: Vec<(FunctionId, Tree)>,
    pub(super) accesses: Accesses,
}

pub struct Found {
    pub sites: Vec<Site>,
    pub defaults: Vec<FoundDefault>,
    pub trees: Vec<(FunctionId, Tree)>,
    pub accesses: Vec<Access>,
}

impl<'c, 'arena> Body<'c, 'arena> {
    pub fn new(
        classes: Classes<'c>,
        names: &'c ResolvedNames<'arena>,
        artifacts: &'c AnalysisArtifacts,
        result: &AnalysisResult,
        file: &'c File,
    ) -> Self {
        let scopes = vec![Scope::new(classes.functions.main_of(file))];
        Self {
            classes,
            names,
            uses: Uses::default(),
            is_strict: false,
            incomplete_matches: incomplete_matches(result),
            artifacts,
            file,
            inside: vec![],
            scopes,
            sites: vec![],
            defaults: vec![],
            trees: vec![],
            accesses: Accesses::default(),
        }
    }

    pub fn into_found(self) -> Found {
        Found {
            sites: self.sites,
            defaults: self.defaults,
            trees: self.trees,
            accesses: self.accesses.found,
        }
    }

    pub fn walk(&mut self, node: Node<'arena, 'arena>) {
        if self.file.file_type.is_host() {
            self.static_access(node);
        }
        self.implicit(node);
        match node {
            Node::AttributeList(_) => {}
            Node::Program(_) => self.walk_scope(Scope::new(self.scope().function), node),
            Node::Class(class) => {
                self.walk_class(ascii_lowercase_word(self.names.get(&class.name)), node)
            }
            Node::Interface(class) => {
                self.walk_class(ascii_lowercase_word(self.names.get(&class.name)), node)
            }
            Node::Trait(class) => {
                self.walk_class(ascii_lowercase_word(self.names.get(&class.name)), node)
            }
            Node::Enum(class) => {
                self.walk_class(ascii_lowercase_word(self.names.get(&class.name)), node)
            }
            Node::AnonymousClass(class) => {
                let name = get_anonymous_class_name(self.file, class.span());
                self.create_anonymous(class, name);
                self.walk_class(name, node);
            }
            Node::Function(function) => {
                let name = (
                    empty_word(),
                    ascii_lowercase_word(self.names.get(&function.name)),
                );
                self.walk_named(
                    function.span(),
                    Some(name),
                    Some(&function.parameter_list),
                    node,
                );
            }
            Node::Method(method) => {
                let class = self.inside.last().copied().unwrap_or_else(empty_word);
                let name = (class, ascii_lowercase_word(method.name.value));
                self.walk_named(
                    method.span(),
                    Some(name),
                    Some(&method.parameter_list),
                    node,
                );
            }
            Node::PropertyHook(hook) => {
                self.walk_named(hook.span(), None, hook.parameter_list.as_ref(), node)
            }
            Node::Closure(closure) => {
                let used = closure
                    .use_clause
                    .iter()
                    .flat_map(|clause| clause.variables.iter());
                let used: Vec<_> = used.map(|used| used.variable.name).collect();
                self.walk_closure(
                    closure.span(),
                    |name| used.contains(&name),
                    &closure.parameter_list,
                    node,
                );
            }
            Node::ArrowFunction(closure) => {
                self.walk_closure(closure.span(), |_| true, &closure.parameter_list, node);
            }
            Node::FunctionLikeParameterList(list) => {
                for (position, parameter) in list.parameters.iter().enumerate() {
                    self.walk_parameter(position, parameter);
                }
            }
            Node::Assignment(assignment) => {
                self.walk_children(node);
                self.assign(assignment.lhs, assignment.rhs);
            }
            Node::Foreach(foreach) => {
                self.overwrite_items(foreach);
                self.walk_children(node);
            }
            Node::Call(call) => {
                self.call(call);
                self.walk_children(node);
            }
            Node::Instantiation(new) => {
                self.create(new);
                self.walk_children(node);
            }
            Node::Pipe(pipe) => {
                self.pipe(pipe);
                self.walk_children(node);
            }
            _ => {
                self.construct(node);
                self.walk_children(node);
            }
        }
    }

    pub(super) fn record(
        &mut self,
        at: Span,
        name: impl FnOnce(&Self) -> String,
        target: Callees,
        arguments: impl Into<Arguments>,
    ) {
        let Arguments {
            given,
            written,
            filled,
        } = arguments.into();
        let line = self.line(at);
        let is_own = self.file.file_type.is_host();
        let has_a_name = is_own || !target.is_known() || !target.parameters.is_empty();
        self.sites.push(Site {
            caller: self.scope().function,
            name: if has_a_name {
                name(self)
            } else {
                String::new()
            },
            line,
            range: (at.start.offset, at.end.offset),
            target,
            arguments: given,
            written,
            filled,
        });
    }

    pub(super) fn scope(&self) -> &Scope<'arena> {
        &self.scopes[self.scopes.len() - 1]
    }

    pub(super) fn class(&self) -> Option<&'c ClassLikeMetadata> {
        self.inside
            .last()
            .and_then(|name| self.classes.find(name.as_bytes()))
    }

    pub(super) fn kind(&self, expression: &Expression<'arena>) -> Option<&'c TUnion> {
        self.artifacts.get_expression_type(expression).or_else(|| {
            self.artifacts
                .get_expression_type(expression.unparenthesized())
        })
    }

    pub(super) fn kind_of(&self, node: &impl HasSpan) -> Option<&'c TUnion> {
        self.artifacts.get_expression_type(node)
    }

    pub(super) fn text(&self, node: &impl HasSpan) -> String {
        let span = node.span();
        let text = &self.file.contents[span.start.offset as usize..span.end.offset as usize];
        let text = String::from_utf8_lossy(text);
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub(super) fn line(&self, at: Span) -> u32 {
        self.file.line_number(at.start.offset) + 1
    }

    fn walk_children(&mut self, node: Node<'arena, 'arena>) {
        node.visit_children(|child| self.walk(child));
    }

    fn walk_class(&mut self, name: Word, node: Node<'arena, 'arena>) {
        node.visit_children(|child| {
            if matches!(child, Node::PartialArgumentList(_)) {
                self.walk(child);
            } else {
                self.inside.push(name);
                self.walk(child);
                self.inside.pop();
            }
        });
    }

    fn walk_named(
        &mut self,
        span: Span,
        name: Option<Name>,
        parameters: Option<&'arena FunctionLikeParameterList<'arena>>,
        node: Node<'arena, 'arena>,
    ) {
        let functions = self.classes.functions;
        let Some(function) = functions.at(span).or_else(|| functions.by_name(&name?)) else {
            return;
        };
        let scope = Scope::new(function);
        self.walk_scope(
            parameters.into_iter().fold(scope, Scope::with_parameters),
            node,
        );
    }

    fn walk_closure(
        &mut self,
        span: Span,
        captured: impl Fn(&[u8]) -> bool,
        parameters: &'arena FunctionLikeParameterList<'arena>,
        node: Node<'arena, 'arena>,
    ) {
        let function = self.closure(span);
        let mut scope = Scope::new(function).with_captured(self.scope(), captured);
        if matches!(node, Node::ArrowFunction(_)) {
            scope = scope.with_statics_of(self.scope());
        }
        self.walk_scope(scope.with_parameters(parameters), node);
    }

    fn walk_parameter(
        &mut self,
        position: usize,
        parameter: &'arena FunctionLikeParameter<'arena>,
    ) {
        Node::FunctionLikeParameter(parameter).visit_children(|child| {
            let first = self.sites.len();
            self.walk(child);
            let is_the_default = matches!(child, Node::FunctionLikeParameterDefaultValue(_));
            if is_the_default && self.sites.len() > first {
                let name = parameter.variable.name;
                let of = DefaultValue {
                    function: self.scope().function,
                    position: position as u32,
                    parameter: word(name.strip_prefix(b"$").unwrap_or(name)),
                };
                let sites = self.sites.split_off(first);
                let is_own = self.file.file_type.is_host();
                let tree = is_own.then(|| self.tree(child, &[], &sites));
                self.defaults.push(FoundDefault { of, sites, tree });
            }
        });
    }

    fn walk_scope(&mut self, scope: Scope<'arena>, node: Node<'arena, 'arena>) {
        let function = scope.function;
        let first = self.sites.len();
        self.scopes.push(scope);
        self.walk_children(node);
        if self.file.file_type.is_host() {
            let (before, sites) = self.sites.split_at(first);
            self.trees.push((function, self.tree(node, before, sites)));
        }
        self.scopes.pop();
    }

    pub(super) fn closure(&self, span: Span) -> FunctionId {
        self.classes
            .functions
            .at(span)
            .unwrap_or(self.scope().function)
    }

    fn assign(&mut self, target: &'arena Expression<'arena>, value: &'arena Expression<'arena>) {
        let keeps_the_parameter =
            self.scope().parameter(target).is_some() && self.value(value).is_known();
        if !keeps_the_parameter {
            self.overwrite(target);
        }
    }

    fn overwrite_items(&mut self, foreach: &'arena Foreach<'arena>) {
        match &foreach.target {
            ForeachTarget::Value(target) => self.overwrite(target.value),
            ForeachTarget::KeyValue(target) => self.overwrite(target.value),
        }
    }

    fn overwrite(&mut self, target: &Expression<'arena>) {
        self.scope_mut().overwrite(target);
    }

    pub(super) fn scope_mut(&mut self) -> &mut Scope<'arena> {
        let innermost = self.scopes.len() - 1;
        &mut self.scopes[innermost]
    }

    fn pipe(&mut self, pipe: &'arena Pipe<'arena>) {
        let target = self.called_value(pipe.callable);
        let arguments = vec![Given {
            position: 0,
            value: self.value(pipe.input),
        }];
        let name = |body: &Self| body.text(pipe.callable);
        self.record(pipe.callable.span(), name, target, arguments);
    }

    pub(super) fn called_value(&self, expression: &'arena Expression<'arena>) -> Callees {
        let value = self.value(expression);
        if value.is_empty() {
            Callees::unknown(ANY_CALLABLE)
        } else {
            Callees {
                nothing: false,
                ..value
            }
        }
    }
}

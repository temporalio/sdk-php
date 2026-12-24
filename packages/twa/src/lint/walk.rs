use super::arguments::{Arguments, Supplied};
use super::body::{Call, Callback, Condition, Found, MethodName, Receiver};
use super::dropped_promise::list_variable;
use super::file::{Scan, text};
use super::output::OUTPUT;
use super::process::PROCESS;
use super::process_end;
use super::replay::{is_choice, is_described_call};
use super::rule::{instance_reason, variable_reason};
use super::shared_state::SHARED_STATE;
use super::{CONSTRUCTOR, WORKFLOW};
use mago_span::HasSpan;
use mago_syntax::cst;
use mago_syntax::walker::{self, Walker};
use std::collections::HashSet;

impl<'ast, 'arena> Walker<'ast, 'arena, Found<'arena>> for Scan<'_> {
    fn walk_block(&self, block: &'ast cst::Block<'arena>, found: &mut Found<'arena>) {
        for statement in block.statements.iter() {
            self.walk_statement(statement, found);
            if matches!(statement, cst::Statement::Return(_))
                || matches!(statement,cst::Statement::Expression(item) if matches!(item.expression.unparenthesized(),cst::Expression::Throw(_)))
            {
                break;
            }
        }
    }

    fn walk_in_statement_expression(&self, statement: &'ast cst::ExpressionStatement<'arena>, found: &mut Found<'arena>) {
        if let cst::Expression::Assignment(assignment) = statement.expression.unparenthesized() {
            if matches!(assignment.operator, cst::AssignmentOperator::Assign(_))
                && let Some(variable) = list_variable(assignment.lhs)
            {
                let promises = self.promises(assignment.rhs, found);
                found.promises.extend(promises.into_iter().map(|promise| (variable.clone(), promise)));
            }
        } else if let Some(promise) = self.promise(statement.expression, found) {
            found.calls.push(promise);
        }
    }

    fn walk_if(&self, item: &'ast cst::If<'arena>, found: &mut Found<'arena>) {
        self.if_branches(item, found);
    }

    fn walk_if_statement_body_else_if_clause(&self, item: &'ast cst::IfStatementBodyElseIfClause<'arena>, found: &mut Found<'arena>) {
        self.guard(item.condition, found, false, |found| self.walk_statement(item.statement, found));
    }

    fn walk_conditional(&self, item: &'ast cst::Conditional<'arena>, found: &mut Found<'arena>) {
        self.guard(item.condition, found, found.result == Some(item.span().start.offset), |found| {
            if let Some(then) = item.then {
                self.walk_expression(then, found);
            }
            self.walk_expression(item.r#else, found);
        });
    }

    fn walk_binary(&self, item: &'ast cst::Binary<'arena>, found: &mut Found<'arena>) {
        if matches!(item.operator, cst::BinaryOperator::And(_) | cst::BinaryOperator::Or(_) | cst::BinaryOperator::LowAnd(_) | cst::BinaryOperator::LowOr(_)) {
            self.guard(item.lhs, found, found.result == Some(item.span().start.offset), |found| self.walk_expression(item.rhs, found));
        } else {
            walker::walk_binary(self, item, found);
        }
    }

    fn walk_match(&self, item: &'ast cst::Match<'arena>, found: &mut Found<'arena>) {
        self.match_arms(item, found);
    }

    fn walk_while(&self, item: &'ast cst::While<'arena>, found: &mut Found<'arena>) {
        self.replayed(item.condition, found);
        walker::walk_while(self, item, found);
    }

    fn walk_do_while(&self, item: &'ast cst::DoWhile<'arena>, found: &mut Found<'arena>) {
        walker::walk_do_while(self, item, found);
        self.replayed(item.condition, found);
    }

    fn walk_for(&self, item: &'ast cst::For<'arena>, found: &mut Found<'arena>) {
        for initialization in item.initializations.iter() {
            self.walk_expression(initialization, found);
        }
        for condition in item.conditions.iter() {
            self.replayed(condition, found);
            self.walk_expression(condition, found);
        }
        for increment in item.increments.iter() {
            self.walk_expression(increment, found);
        }
        self.walk_for_body(&item.body, found);
    }

    fn walk_switch(&self, item: &'ast cst::Switch<'arena>, found: &mut Found<'arena>) {
        self.switch_cases(item, found);
    }

    fn walk_arrow_function(&self, arrow: &'ast cst::ArrowFunction<'arena>, found: &mut Found<'arena>) {
        let scan = Scan { parameters: Some(&arrow.parameter_list), is_callback: true, ..*self };
        let values = found.values.clone();
        for param in arrow.parameter_list.parameters.iter() {
            found.values.remove(&text(param.variable.name));
        }
        scan.replayed(arrow.expression, found);
        walker::walk_arrow_function(&scan, arrow, found);
        found.values = values;
    }

    fn walk_closure(&self, closure: &'ast cst::Closure<'arena>, found: &mut Found<'arena>) {
        walker::walk_closure(&Scan { is_callback: true, ..*self }, closure, found);
    }

    fn walk_function_call(&self, call: &'ast cst::FunctionCall<'arena>, found: &mut Found<'arena>) {
        if !is_described_call(call) {
            self.replayed_arguments(&call.argument_list, found);
        }
        walker::walk_function_call(self, call, found);
    }

    fn walk_method_call(&self, call: &'ast cst::MethodCall<'arena>, found: &mut Found<'arena>) {
        if !self.is_logger(call.object, found) {
            self.replayed_arguments(&call.argument_list, found);
        }
        walker::walk_method_call(self, call, found);
    }

    fn walk_null_safe_method_call(&self, call: &'ast cst::NullSafeMethodCall<'arena>, found: &mut Found<'arena>) {
        self.replayed_arguments(&call.argument_list, found);
        walker::walk_null_safe_method_call(self, call, found);
    }

    fn walk_instantiation(&self, item: &'ast cst::Instantiation<'arena>, found: &mut Found<'arena>) {
        if let Some(list) = &item.argument_list {
            self.replayed_arguments(list, found);
        }
        walker::walk_instantiation(self, item, found);
    }

    fn walk_anonymous_class(&self, class: &'ast cst::AnonymousClass<'arena>, found: &mut Found<'arena>) {
        if let Some(arguments) = &class.argument_list {
            self.walk_partial_argument_list(arguments, found);
        }
        let scan = Scan { owner: None, parameters: None, is_callback: false, ..*self };
        for member in class.members.iter() {
            scan.walk_class_like_member(member, found);
        }
    }

    fn walk_in_function_call(&self, call: &'ast cst::FunctionCall<'arena>, found: &mut Found<'arena>) {
        self.function_call(call.function, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
    }

    fn walk_in_throw(&self, _item: &'ast cst::Throw<'arena>, found: &mut Found<'arena>) {
        found.calls.push(Call::Effect);
    }

    fn walk_in_yield(&self, _item: &'ast cst::Yield<'arena>, found: &mut Found<'arena>) {
        found.calls.push(Call::Effect);
    }

    fn walk_return(&self, item: &'ast cst::Return<'arena>, found: &mut Found<'arena>) {
        let sources = item.value.map_or_else(Vec::new, |value| self.inputs(value, found, &mut HashSet::new()));
        let hit = item.value.filter(|value| !is_choice(value)).map(|value| self.replay_hit(value));
        found.calls.push(Call::Return(sources, hit));
        if let Some(value) = item.value.filter(|_| self.is_callback) {
            self.replayed(value, found);
        }
        if let Some(value) = item.value
            && matches!(value.unparenthesized(), cst::Expression::Closure(_) | cst::Expression::ArrowFunction(_))
        {
            let mut callback = Found { values: found.values.clone(), ..Found::default() };
            self.walk_expression(value, &mut callback);
            found.calls.push(Call::Branch { condition: Condition::ReturnedClosure, hits: callback.hits, calls: callback.calls });
        } else {
            let previous = found.result;
            found.result = item.value.map(|value| value.unparenthesized().span().start.offset);
            walker::walk_return(self, item, found);
            found.result = previous;
        }
    }

    fn walk_static_method_call(&self, call: &'ast cst::StaticMethodCall<'arena>, found: &mut Found<'arena>) {
        if !is_side_effect(self, call) {
            self.replayed_arguments(&call.argument_list, found);
            return walker::walk_static_method_call(self, call, found);
        }
        found.calls.push(Call::Effect);
        for argument in call.argument_list.arguments.iter() {
            let value = argument.value().unparenthesized();
            match value {
                cst::Expression::Variable(cst::Variable::Direct(var)) if found.callbacks.contains_key(&text(var.name)) => {}
                cst::Expression::Access(cst::Access::Property(access)) if matches!(self.receiver(access.object, found), Some(Receiver::This)) => {
                    if let cst::ClassLikeMemberSelector::Identifier(name) = &access.property {
                        found.calls.push(Call::Method {
                            given: Supplied::default(),
                            receiver: Receiver::This,
                            name: MethodName::Known(format!("${}", text(name.value))),
                        });
                    }
                }
                cst::Expression::Closure(closure) => self.walk_function_like_parameter_list(&closure.parameter_list, found),
                cst::Expression::ArrowFunction(arrow) => self.walk_function_like_parameter_list(&arrow.parameter_list, found),
                cst::Expression::Call(_) => {
                    let first = found.calls.len();
                    self.walk_expression(value, found);
                    if let Some(Call::Method { given, .. } | Call::Function { given, .. }) = found.calls.get_mut(first) {
                        given.side_effect = true;
                    }
                }
                _ => self.walk_expression(value, found),
            }
        }
    }

    fn walk_in_static_method_call(&self, call: &'ast cst::StaticMethodCall<'arena>, found: &mut Found<'arena>) {
        if let Some(receiver) = self.class_receiver(call.class).map(|pair| pair.0).or_else(|| self.receiver(call.class, found)) {
            self.static_call(receiver, self.method_name(&call.method, found), call, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
        }
    }

    fn walk_in_property_access(&self, access: &'ast cst::PropertyAccess<'arena>, found: &mut Found<'arena>) {
        if let (Some(receiver), cst::ClassLikeMemberSelector::Identifier(name)) = (self.receiver(access.object, found), &access.property) {
            found.calls.push(Call::Method {
                given: Supplied::default(),
                receiver: receiver.clone(),
                name: MethodName::Known(format!("${}", text(name.value))),
            });
            found.calls.push(Call::Method { given: Supplied::default(), receiver, name: MethodName::Known(format!("${}()", text(name.value))) });
        }
    }

    fn walk_in_method_call(&self, call: &'ast cst::MethodCall<'arena>, found: &mut Found<'arena>) {
        self.method_call(call.object, &call.method, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
    }

    fn walk_in_null_safe_method_call(&self, call: &'ast cst::NullSafeMethodCall<'arena>, found: &mut Found<'arena>) {
        self.method_call(call.object, &call.method, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
    }

    fn walk_in_instantiation(&self, item: &'ast cst::Instantiation<'arena>, found: &mut Found<'arena>) {
        let Some((receiver, class)) = self.constructed(item.class, found) else {
            return;
        };
        if let Some(reason) = instance_reason(self, found, &class, item.argument_list.as_ref().map(|list| Arguments::List(list.arguments.as_slice()))) {
            self.hit(item, format!("new {class}()"), reason, found);
        }
        found.calls.push(Call::Method {
            given: Supplied::from_list(item.argument_list.as_ref().map(|args| Arguments::List(args.arguments.as_slice()))),
            receiver,
            name: MethodName::Known(CONSTRUCTOR.into()),
        });
    }

    fn walk_in_unset(&self, statement: &'ast cst::Unset<'arena>, found: &mut Found<'arena>) {
        for value in statement.values.iter() {
            if let cst::Expression::Variable(cst::Variable::Direct(var)) = value {
                found.values.remove(&text(var.name));
                found.references.remove(&text(var.name));
            }
            self.write(value, found);
        }
    }

    fn walk_assignment(&self, assignment: &'ast cst::Assignment<'arena>, found: &mut Found<'arena>) {
        self.assigned_value(assignment, found);
    }

    fn walk_in_assignment(&self, assignment: &'ast cst::Assignment<'arena>, found: &mut Found<'arena>) {
        self.assigned_variable(assignment, found);
    }

    fn walk_in_binary(&self, binary: &'ast cst::Binary<'arena>, found: &mut Found<'arena>) {
        if binary.operator.is_concatenation() {
            self.as_string(binary.lhs, found);
            self.as_string(binary.rhs, found);
        }
    }

    fn walk_in_string_part(&self, part: &'ast cst::StringPart<'arena>, found: &mut Found<'arena>) {
        match part {
            cst::StringPart::Expression(value) => self.as_string(value, found),
            cst::StringPart::BracedExpression(value) => self.as_string(value.expression, found),
            _ => {}
        }
    }

    fn walk_in_unary_prefix(&self, unary: &'ast cst::UnaryPrefix<'arena>, found: &mut Found<'arena>) {
        if matches!(unary.operator, cst::UnaryPrefixOperator::StringCast(..)) {
            self.as_string(unary.operand, found);
        }
        if matches!(unary.operator, cst::UnaryPrefixOperator::PreIncrement(_) | cst::UnaryPrefixOperator::PreDecrement(_)) {
            self.write(unary.operand, found);
        }
    }

    fn walk_in_unary_postfix(&self, unary: &'ast cst::UnaryPostfix<'arena>, found: &mut Found<'arena>) {
        self.write(unary.operand, found);
    }

    fn walk_in_static(&self, statement: &'ast cst::Static<'arena>, found: &mut Found<'arena>) {
        for item in statement.items.iter() {
            let variable = match item {
                cst::StaticItem::Abstract(item) => &item.variable,
                cst::StaticItem::Concrete(item) => &item.variable,
            };
            self.hit(statement, format!("static {}", String::from_utf8_lossy(variable.name)), SHARED_STATE, found);
        }
    }

    fn walk_in_global(&self, statement: &'ast cst::Global<'arena>, found: &mut Found<'arena>) {
        for variable in statement.variables.iter() {
            self.hit(statement, format!("global {}", self.source(variable)), SHARED_STATE, found);
        }
    }

    fn walk_in_direct_variable(&self, variable: &'ast cst::DirectVariable<'arena>, found: &mut Found<'arena>) {
        let name = text(variable.name);
        if let Some(callback) = found.callbacks.remove(&name) {
            match &callback {
                Callback::Bound(hits, calls) => {
                    found.hits.extend_from_slice(hits);
                    found.calls.extend_from_slice(calls);
                }
                Callback::ByReference(value) => self.walk_expression(value, found),
            }
            found.callbacks.insert(name, callback);
        }
        if let Some(reason) = variable_reason(variable.name) {
            self.hit(variable, String::from_utf8_lossy(variable.name).into_owned(), reason, found);
        }
    }

    fn walk_in_echo(&self, echo: &'ast cst::Echo<'arena>, found: &mut Found<'arena>) {
        for value in echo.values.iter() {
            self.as_string(value, found);
        }
        self.hit(echo, "echo".into(), OUTPUT, found);
    }

    fn walk_in_echo_tag(&self, echo: &'ast cst::EchoTag<'arena>, found: &mut Found<'arena>) {
        for value in echo.values.iter() {
            self.as_string(value, found);
        }
        self.hit(echo, "echo".into(), OUTPUT, found);
    }

    fn walk_in_exit_construct(&self, exit: &'ast cst::ExitConstruct<'arena>, found: &mut Found<'arena>) {
        self.hit(exit, "exit".into(), process_end::REASON, found);
    }

    fn walk_in_die_construct(&self, die: &'ast cst::DieConstruct<'arena>, found: &mut Found<'arena>) {
        self.hit(die, "die".into(), process_end::REASON, found);
    }

    fn walk_in_print_construct(&self, print: &'ast cst::PrintConstruct<'arena>, found: &mut Found<'arena>) {
        self.as_string(print.value, found);
        self.hit(print, "print".into(), OUTPUT, found);
    }

    fn walk_in_shell_execute_string(&self, string: &'ast cst::ShellExecuteString<'arena>, found: &mut Found<'arena>) {
        self.hit(string, "backtick operator".into(), PROCESS, found);
    }
}

pub(super) fn is_side_effect(scan: &Scan, call: &cst::StaticMethodCall) -> bool {
    let class = match call.class {
        cst::Expression::Identifier(identifier) => scan.class_name(identifier),
        _ => return false,
    };

    class.eq_ignore_ascii_case(WORKFLOW)
        && matches!(&call.method, cst::ClassLikeMemberSelector::Identifier(name) if name.value.eq_ignore_ascii_case(b"sideEffect"))
}

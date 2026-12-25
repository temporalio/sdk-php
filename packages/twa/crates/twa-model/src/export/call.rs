use super::arguments::method;
use super::inline::{Copied, Inline, empty};
use super::{names, own};
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Argument, End, FunctionId, Instruction, Line, Name, Nothing, Operand, Register};
use twa_ir::values::CallSite;

pub(super) struct Call<'a> {
    pub site: CallSite,
    pub target: &'a Operand,
    pub arguments: &'a [Argument],
    pub into: Register,
    pub line: Line,
}

impl<'a> Inline<'a> {
    pub fn dispatch(&mut self, copied: &Copied<'a>, call: &Call<'_>, contexts: &BTreeSet<ContextId>) -> bool {
        let mut contexts = contexts.iter().copied();
        let last = contexts.next_back().expect("a call with a target");
        if contexts.len() == 0 {
            return self.call(copied, call, last);
        }
        let next = self.block(call.line);
        for context in contexts {
            let test = self.test(copied, call, context);
            let test = self.computed(test, call.line);
            let (then, otherwise) = (self.block(call.line), self.block(call.line));
            self.routine.blocks[self.current].end = End::Branch { condition: test, then, otherwise };
            self.current = then;
            self.call_and_go(copied, call, context, next);
            self.current = otherwise;
        }
        self.call_and_go(copied, call, last, next);
        self.coroutines.remove(&call.into);
        self.current = next;

        true
    }

    fn test(&self, copied: &Copied<'a>, call: &Call<'_>, context: ContextId) -> Instruction<Nothing> {
        let own = self.bound.routine(context);
        let Some((owner, targets)) = method(&copied.own.routine, call.site, call.target) else {
            let name = names::entry(&own.routine.name, context);

            return own::compute(own::IS, vec![self.rename(copied).operand(call.target), Operand::text(name)]);
        };
        let is_own = |(class, function): &&(Name, FunctionId)| own.key.class.as_ref().is_none_or(|own| own == class) && *function == own.key.function;
        let classes = targets.iter().filter(is_own).map(|(class, _)| Operand::text(&**class));

        own::compute(own::HAS_CLASS, [self.rename(copied).operand(owner)].into_iter().chain(classes).collect())
    }

    fn call_and_go(&mut self, copied: &Copied<'a>, call: &Call<'_>, context: ContextId, next: usize) {
        if self.call(copied, call, context) {
            self.routine.blocks[self.current].end = End::Jump(next);
        }
    }

    fn call(&mut self, copied: &Copied<'a>, call: &Call<'_>, context: ContextId) -> bool {
        let given = match self.given(copied, call, context) {
            Ok(given) => given,
            Err(reason) => return self.cut(&format!("{reason} at"), call.line),
        };
        if !self.bound.routine(context).routine.is_coroutine {
            return self.enter(context, &given, call.into, call.line);
        }
        let target = self.rename(copied).operand(call.target);
        let value = self.coroutine(context, &given, target, call.line);
        self.push(Some(call.into), value, call.line);
        self.coroutines.insert(call.into, (context, given));

        true
    }

    fn block(&mut self, line: Line) -> usize {
        let handler = self.routine.blocks[self.current].handler;
        self.routine.blocks.push(empty(line, handler));

        self.routine.blocks.len() - 1
    }
}

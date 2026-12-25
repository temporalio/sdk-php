use super::routine::Draft;
use crate::language::{self, Mode, Operator, function};
use crate::late::{Called, Callee, ClassReference, Iteration, Late, Routine};
use twa_ir::graph::{BlockId, End, Instruction, Link, Operand, Parameter, Passing, Place, Reach, Slot};

const SOURCE: Slot = 0;
const POSITION: Slot = 1;
const SLOTS: [&str; 2] = ["source", "position"];
const AGGREGATE: &str = "IteratorAggregate";
const ITERATOR: &str = "Iterator";
const TRAVERSABLE: &str = "Traversable";
const NO_ITERATOR: &str = "::getIterator() must be traversable or implement interface Iterator";

pub(super) fn turn(iteration: Iteration, is_shared: bool) -> Routine {
    let mut draft = Draft::default();
    let first = draft.block();
    match (iteration, is_shared) {
        (Iteration::Start, _) => start(&mut draft, first),
        (Iteration::StartShared, _) => start_shared(&mut draft, first),
        (Iteration::Next, false) => {
            let (own, other) = split(&mut draft, first);
            next(&mut draft, own);
            has_item(&mut draft, other);
        }
        (Iteration::Next, true) => has_item(&mut draft, first),
        (Iteration::Item, _) => item(&mut draft, first, "current", Operator::ItemAt),
        (Iteration::Key, false) => item(&mut draft, first, "key", Operator::KeyAt),
        (Iteration::Key, true) => array_item(&mut draft, first, Operator::KeyAt),
        (Iteration::SharedItem, _) => {
            let key = draft.compute(first, Operator::KeyAt, vec![Operand::Slot(SOURCE), Operand::Slot(POSITION)]);
            let cell = draft.emit(first, Instruction::Refer(Place::slot(SOURCE).with(Link::Index(key))));
            draft.end(first, End::Return(cell));
        }
    }

    draft.routine("foreach", &SLOTS, parameters(is_shared))
}

pub(super) fn following() -> Routine {
    let mut draft = Draft::default();
    let [first, later, kept, compared, moved, item, end] = std::array::from_fn(|_| draft.block());
    let part =
        |draft: &mut Draft, block, index| draft.emit(block, Instruction::Load(Place::slot(POSITION).with(Link::Index(Operand::int(index))), Mode::Value.row()));
    let position = part(&mut draft, first, 0);
    let key = part(&mut draft, first, 1);
    draft.run(first, Instruction::Store(Place::slot(POSITION), position));
    let is_first = draft.compute(first, Operator::Identical, vec![Operand::Slot(POSITION), Operand::int(0)]);
    draft.end(first, End::Branch { condition: is_first, then: kept, otherwise: later });
    let count = draft.compute(later, Operator::Count, vec![Operand::Slot(SOURCE)]);
    let is_inside = draft.compute(later, Operator::LessOrEqual, vec![Operand::Slot(POSITION), count]);
    draft.end(later, End::Branch { condition: is_inside, then: compared, otherwise: end });
    let now = draft.compute(compared, Operator::KeyAt, vec![Operand::Slot(SOURCE), Operand::Slot(POSITION)]);
    let is_kept = draft.compute(compared, Operator::Identical, vec![now, key]);
    draft.end(compared, End::Branch { condition: is_kept, then: kept, otherwise: item });
    let next = draft.compute(kept, Operator::Add, vec![Operand::Slot(POSITION), Operand::int(1)]);
    draft.run(kept, Instruction::Store(Place::slot(POSITION), next));
    draft.end(kept, End::Jump(moved));
    let count = draft.compute(moved, Operator::Count, vec![Operand::Slot(SOURCE)]);
    let is_inside = draft.compute(moved, Operator::LessOrEqual, vec![Operand::Slot(POSITION), count]);
    draft.end(moved, End::Branch { condition: is_inside, then: item, otherwise: end });
    let key = draft.compute(item, Operator::KeyAt, vec![Operand::Slot(SOURCE), Operand::Slot(POSITION)]);
    let state = draft.compute(item, Operator::Array, vec![Operand::Slot(POSITION), key]);
    draft.end(item, End::Return(state));
    let state = draft.compute(end, Operator::Array, vec![Operand::Slot(POSITION), Operand::NULL]);
    draft.end(end, End::Return(state));

    draft.routine("foreach", &SLOTS, parameters(true))
}

fn parameters(is_shared: bool) -> Vec<Parameter> {
    let passing = if is_shared { Passing::Cell } else { Passing::Value };
    let all = [passing, Passing::Value].into_iter().enumerate();

    all.map(|(slot, passing)| Parameter { slot, passing, is_variadic: false, default: None }).collect()
}

fn start(draft: &mut Draft, first: BlockId) {
    let [inner, aggregate, other, open, wrong] = std::array::from_fn(|_| draft.block());
    let (plain, rewound, items) = (draft.block(), draft.block(), draft.block());
    let test = is_a(draft, first, AGGREGATE);
    draft.end(first, End::Branch { condition: test, then: inner, otherwise: plain });
    let class = of_source(draft, inner, "get_class");
    let found = method(draft, inner, "getIterator");
    draft.run(inner, Instruction::Store(Place::slot(SOURCE), found));
    let test = is_a(draft, inner, ITERATOR);
    draft.end(inner, End::Branch { condition: test, then: rewound, otherwise: aggregate });
    let test = is_a(draft, aggregate, AGGREGATE);
    draft.end(aggregate, End::Branch { condition: test, then: inner, otherwise: other });
    let test = is_a(draft, other, TRAVERSABLE);
    draft.end(other, End::Branch { condition: test, then: open, otherwise: wrong });
    let rewind = language::method(ITERATOR, "rewind").expect("a method of PHP").row();
    draft.emit(open, Instruction::Compute(rewind, vec![Operand::Slot(SOURCE)]));
    draft.end(open, End::Return(Operand::Slot(SOURCE)));
    let message = draft.compute(wrong, Operator::Concat, vec![Operand::text("Objects returned by "), class]);
    let message = draft.compute(wrong, Operator::Concat, vec![message, Operand::text(NO_ITERATOR)]);
    let error = draft.compute(wrong, Operator::Throwable, vec![Operand::text("Exception"), message, Operand::NULL]);
    draft.end(wrong, End::Throw(error));
    let test = is_a(draft, plain, ITERATOR);
    draft.end(plain, End::Branch { condition: test, then: rewound, otherwise: items });
    method(draft, rewound, "rewind");
    draft.end(rewound, End::Return(Operand::Slot(SOURCE)));
    let array = draft.compute(items, Operator::Items, vec![Operand::Slot(SOURCE)]);
    draft.end(items, End::Return(array));
}

fn start_shared(draft: &mut Draft, first: BlockId) {
    let (object, plain, array, other) = (draft.block(), draft.block(), draft.block(), draft.block());
    let is_object = of_source(draft, first, "is_object");
    draft.end(first, End::Branch { condition: is_object, then: object, otherwise: plain });
    let unknown = draft.unknown(object, "a loop by reference over an object", Reach::Frame);
    draft.end(object, End::Return(unknown));
    let is_array = of_source(draft, plain, "is_array");
    draft.end(plain, End::Branch { condition: is_array, then: array, otherwise: other });
    let cell = draft.emit(array, Instruction::Refer(Place::slot(SOURCE)));
    draft.end(array, End::Return(cell));
    let items = draft.compute(other, Operator::Items, vec![Operand::Slot(SOURCE)]);
    let cell = draft.emit(other, Instruction::Refer(Place::value(items)));
    draft.end(other, End::Return(cell));
}

fn of_source(draft: &mut Draft, block: BlockId, name: &str) -> Operand {
    let row = function(name).expect("a function of PHP").row();

    draft.emit(block, Instruction::Compute(row, vec![Operand::Slot(SOURCE)]))
}

fn next(draft: &mut Draft, first: BlockId) {
    let (later, test) = (draft.block(), draft.block());
    let is_first = draft.compute(first, Operator::Identical, vec![Operand::Slot(POSITION), Operand::int(1)]);
    draft.end(first, End::Branch { condition: is_first, then: test, otherwise: later });
    method(draft, later, "next");
    draft.end(later, End::Jump(test));
    let valid = method(draft, test, "valid");
    let valid = draft.compute(test, Operator::ToBool, vec![valid]);
    draft.end(test, End::Return(valid));
}

fn has_item(draft: &mut Draft, block: BlockId) {
    let count = draft.compute(block, Operator::Count, vec![Operand::Slot(SOURCE)]);
    let has_item = draft.compute(block, Operator::LessOrEqual, vec![Operand::Slot(POSITION), count]);
    draft.end(block, End::Return(has_item));
}

fn item(draft: &mut Draft, first: BlockId, name: &str, operator: Operator) {
    let (own, other) = split(draft, first);
    let value = method(draft, own, name);
    draft.end(own, End::Return(value));
    array_item(draft, other, operator);
}

fn array_item(draft: &mut Draft, block: BlockId, operator: Operator) {
    let value = draft.compute(block, operator, vec![Operand::Slot(SOURCE), Operand::Slot(POSITION)]);
    draft.end(block, End::Return(value));
}

fn split(draft: &mut Draft, first: BlockId) -> (BlockId, BlockId) {
    let (then, otherwise) = (draft.block(), draft.block());
    let condition = is_a(draft, first, ITERATOR);
    draft.end(first, End::Branch { condition, then, otherwise });

    (then, otherwise)
}

fn is_a(draft: &mut Draft, block: BlockId, class: &str) -> Operand {
    draft.emit(block, Late::InstanceOf(Operand::Slot(SOURCE), vec![ClassReference::Named(class.into())]).into())
}

fn method(draft: &mut Draft, block: BlockId, name: &str) -> Operand {
    let callee = Callee::Method { receiver: Operand::Slot(SOURCE), name: Operand::text(name) };

    draft.emit(block, Late::Call(Box::new(Called { callee, arguments: vec![], places: vec![], fixed: vec![], is_weak: false })).into())
}

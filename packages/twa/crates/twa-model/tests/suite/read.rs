use crate::graph::parameter;
use std::rc::Rc;
use twa_ir::graph::{
    Argument, Base, Block, Creation, End, FunctionId, Instruction, Line, Link, Name, Nothing, Operand, Parameter, Passing, Place, Routine, Row, Slot, Step,
};

type Named = fn(&str) -> Rc<Row>;

struct Reader<'a> {
    rest: &'a str,
}

pub fn routines(text: &str, named: Named) -> Vec<Routine<Nothing>> {
    text.split("\n\n").map(|text| routine(text, named)).collect()
}

fn routine(text: &str, named: Named) -> Routine<Nothing> {
    let mut lines = text.trim_end().lines();
    let (_, header) = lines.next().unwrap().split_once(": ").unwrap();
    let (word, header) = header.split_once(' ').unwrap();
    let (name, header) = header.split_once(" [").unwrap();
    let (slots, header) = header.split_once(']').unwrap();
    let (parameters, captures) = header.split_once(" keeps ").unwrap_or((header, ""));
    let slots: Vec<Name> = slots.split(", ").filter(|slot| !slot.is_empty()).map(Into::into).collect();
    let mut routine = Routine {
        name: name.into(),
        receiver: slots.iter().position(|slot| &**slot == "this"),
        slots,
        captures: taken(captures),
        parameters: taken(parameters.trim_start_matches(" takes ")),
        is_coroutine: word == "coroutine",
        registers: 0,
        blocks: vec![],
    };
    for line in lines {
        let own = line.trim_start();
        if own.starts_with('b') {
            routine.blocks.push(block(own));
        } else {
            let (number, own) = own.split_once(": ").unwrap();
            let line = number.parse().unwrap();
            routine.blocks.last_mut().unwrap().line = line;
            step(routine.blocks.last_mut().unwrap(), Reader { rest: own }, line, named);
        }
    }
    let into = |step: &Step<Nothing>| step.into;
    let own = routine.blocks.iter().flat_map(|block| {
        let suspended = if let End::Suspend { into, .. } = block.end { Some(into) } else { None };

        block.steps.iter().filter_map(into).chain(block.error).chain(suspended)
    });
    routine.registers = own.max().map_or(0, |last| last + 1);

    routine
}

fn taken(text: &str) -> Vec<Parameter> {
    let slots = text.split(", ").filter(|slot| !slot.is_empty());

    let own = slots.map(|text| {
        let (slot, default) = text.split_once(" = ").map_or((text, None), |(slot, function)| (slot, Some(FunctionId(function[1..].parse().unwrap()))));
        let passing = if slot.starts_with('&') { Passing::Cell } else { Passing::Value };

        Parameter { default, ..parameter(number(slot.trim_start_matches('&')), passing) }
    });

    own.collect()
}

fn number(text: &str) -> Slot {
    text[1..].parse().unwrap()
}

fn block(text: &str) -> Block<Nothing> {
    let words: Vec<_> = text.split(' ').collect();
    let after = |word| words.iter().position(|own| *own == word).map(|position| number(words[position + 1]));

    Block { steps: vec![], end: End::Exit(Operand::ABSENT), line: 0, handler: after("handler"), error: after("error"), abandon: after("abandon") }
}

fn step(block: &mut Block<Nothing>, mut reader: Reader<'_>, line: Line, named: Named) {
    let into = match reader.rest.split_once(" = ") {
        Some((register, rest)) if register.starts_with('r') && !register.contains(' ') => {
            reader.rest = rest;

            Some(number(register))
        }
        _ => None,
    };
    let word = reader.word();
    let instruction = match word {
        "jump" => return block.end = End::Jump(reader.block()),
        "branch" => return block.end = End::Branch { condition: reader.operand(), then: reader.block(), otherwise: reader.block() },
        "return" => return block.end = End::Return(reader.operand()),
        "throw" => return block.end = End::Throw(reader.operand()),
        "suspend" | "delegate" => {
            let (value, into) = (reader.operand(), into.unwrap());

            return block.end = End::Suspend { value, key: None, delegates: word == "delegate", into, next: reader.block() };
        }
        "load" => {
            let place = reader.place();

            Instruction::Load(place, named(reader.word()))
        }
        "store" => Instruction::Store(reader.place(), reader.operand()),
        "refer" => Instruction::Refer(reader.place()),
        "call" => Instruction::Call(reader.operand(), reader.operands().into_iter().map(Argument::Value).collect()),
        "new" => Instruction::New(reader.creation()),
        name => Instruction::Compute(named(name), reader.operands()),
    };
    block.steps.push(Step { into, instruction, line });
}

impl<'a> Reader<'a> {
    fn word(&mut self) -> &'a str {
        let (word, rest) = self.rest.split_once(' ').unwrap_or((self.rest, ""));
        self.rest = rest;

        word
    }

    fn block(&mut self) -> usize {
        number(self.word())
    }

    fn skip(&mut self, text: &str) -> bool {
        let rest = self.rest.strip_prefix(text);
        self.rest = rest.unwrap_or(self.rest);

        rest.is_some()
    }

    fn operand(&mut self) -> Operand {
        if self.skip("\"") {
            let (text, rest) = self.rest.split_once('"').unwrap();
            self.rest = rest;
            self.skip(" ");

            return Operand::text(text);
        }
        let end = self.rest.find([' ', ',', ')', '[', ']', '.']).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        self.skip(" ");

        match word {
            "absent" => Operand::ABSENT,
            "null" => Operand::NULL,
            "true" => Operand::bool(true),
            "false" => Operand::bool(false),
            _ if word.starts_with('r') => Operand::Register(number(word)),
            _ if word.starts_with('s') => Operand::Slot(number(word)),
            _ if word.starts_with('f') => Operand::Function(FunctionId(word[1..].parse().unwrap())),
            _ => Operand::int(word.parse().unwrap()),
        }
    }

    fn operands(&mut self) -> Vec<Operand> {
        self.skip("(");
        let mut operands = vec![];
        while !self.rest.is_empty() && self.rest != ")" {
            operands.push(self.operand());
            self.skip(", ");
        }

        operands
    }

    fn place(&mut self) -> Place<Nothing> {
        let mut place = match self.operand() {
            Operand::Slot(slot) => Place::slot(slot),
            value => Base::Value(value).into(),
        };
        loop {
            let link = if self.skip("[]") {
                self.skip(" ");

                Link::Append
            } else if self.skip("[") {
                let key = self.operand();
                self.skip("]");
                self.skip(" ");

                Link::Index(key)
            } else if self.skip(".") {
                Link::Field(self.operand())
            } else {
                return place;
            };
            place = place.with(link);
        }
    }

    fn creation(&mut self) -> Creation {
        match self.word() {
            "object" => Creation::Object { class: self.word().into(), fields: self.pairs() },
            "closure" => {
                let Operand::Function(function) = self.operand() else { panic!("a closure without a function") };

                Creation::Closure { function, captures: self.operands() }
            }
            _ => {
                let owner = self.operand();
                let target = |(class, value)| if let Operand::Function(function) = value { (class, function) } else { panic!("a method without a function") };

                Creation::Method { owner, targets: self.pairs().into_iter().map(target).collect() }
            }
        }
    }

    fn pairs(&mut self) -> Vec<(Name, Operand)> {
        let mut pairs = vec![];
        while let Some((name, rest)) = self.rest.split_once(": ") {
            self.rest = rest;
            pairs.push((name.into(), self.operand()));
            self.skip(", ");
        }

        pairs
    }
}

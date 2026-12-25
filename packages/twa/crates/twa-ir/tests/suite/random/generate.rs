use super::number::Numbers;
use crate::program::{Body, Program};
use crate::rows;
use twa_ir::graph::{End, FunctionId, Instruction, Nothing, Operand, Parameter, Passing, Register};

const FUNCTIONS: usize = 6;
pub const CONSTRUCTORS: u64 = 1 << 40;
pub const METHODS: u64 = 1 << 41;
pub const SLOTS: [&str; 5] = ["this", "first", "second", "third", "fourth"];

pub struct Generator<'a> {
    pub last: Option<Instruction<Nothing>>,
    pub numbers: &'a mut Numbers,
    pub body: Body<Nothing>,
    pub written: Vec<Register>,
    pub cells: Vec<Register>,
    pub has_constructors: bool,
}

pub fn program(seed: u64) -> Program {
    let mut numbers = Numbers::new(seed);

    Program::new((0..FUNCTIONS).map(|index| function(&mut numbers, index, seed >= CONSTRUCTORS)).collect()).with_methods(if seed >= METHODS {
        vec![FunctionId(4)]
    } else {
        vec![]
    })
}

fn function(numbers: &mut Numbers, index: usize, has_constructors: bool) -> Body<Nothing> {
    let mut body = Body::new("function", &SLOTS, &[]);
    let mut slots = vec![1, 2, 3];
    let mut parameter = |numbers: &mut Numbers, is_free: bool| Parameter {
        slot: slots.remove(0),
        passing: if index > 0 && numbers.is_one_of(3) { Passing::Cell } else { Passing::Value },
        is_variadic: false,
        default: (is_free && index > 0 && index + 1 < FUNCTIONS && numbers.is_one_of(4)).then(|| FunctionId(u32::try_from(FUNCTIONS - 1).unwrap())),
    };
    if index == 1 || index == 2 {
        body.routine.captures.push(parameter(numbers, false));
    }
    if index + 1 < FUNCTIONS {
        body.routine.parameters.push(parameter(numbers, true));
        body.routine.parameters.push(parameter(numbers, true));
    }
    if index == 3 {
        body.routine.parameters[1] = Parameter { passing: Passing::Value, is_variadic: true, default: None, ..body.routine.parameters[1] };
    }
    body.routine.is_coroutine = index == 2 || index > 0 && index + 1 < FUNCTIONS && numbers.is_one_of(5);
    let mut generator = Generator { last: None, numbers, body, written: vec![], cells: vec![], has_constructors };
    generator.blocks();

    generator.body
}

impl Generator<'_> {
    fn blocks(&mut self) {
        let count = 2 + self.numbers.below(7);
        for _ in 1..count {
            self.body.block();
        }
        for block in 0..count {
            self.body.start(block);
            self.written.clear();
            self.last = None;
            self.cells.clear();
            if block > 0 && self.numbers.is_one_of(3) {
                let register = self.body.register();
                self.body.routine.blocks[block].error = Some(register);
                self.written.push(register);
            }
            for _ in 0..self.numbers.below(6) {
                self.step();
            }
            self.end(count);
            if self.numbers.is_one_of(3) {
                self.body.routine.blocks[block].handler = Some(self.target(count));
            }
            if self.numbers.is_one_of(3) {
                self.body.routine.blocks[block].abandon = Some(self.target(count));
            }
        }
        for block in 0..count {
            if let Some(handler) = self.body.routine.blocks[block].handler
                && self.body.routine.blocks[handler].error.is_none()
            {
                self.body.routine.blocks[block].handler = None;
            }
        }
    }

    fn target(&mut self, count: usize) -> usize {
        1 + self.numbers.below(count - 1)
    }

    fn end(&mut self, count: usize) {
        let end = match self.numbers.below(10) {
            0..=2 => End::Jump(self.target(count)),
            3..=6 => {
                let value = self.operand();
                let row = self.numbers.pick(&[rows::truth(), rows::is_set(), rows::is_int()]).clone();
                let condition = self.body.compute(row, &[value]);

                End::Branch { condition, then: self.target(count), otherwise: self.target(count) }
            }
            7 => {
                let value = if self.numbers.is_one_of(2) { self.body.compute(rows::activity(), &[]) } else { self.operand() };

                End::Suspend { value, key: None, delegates: false, into: self.body.register(), next: self.target(count) }
            }
            8 => End::Return(self.operand()),
            _ => End::Throw(self.operand()),
        };
        self.body.end(end);
    }

    pub fn emit(&mut self, instruction: Instruction<Nothing>) {
        let is_cell = matches!(instruction, Instruction::Refer(_));
        let has_value = !matches!(instruction, Instruction::Bind(..) | Instruction::Unset(_));
        if let Operand::Register(register) = self.body.emit(instruction) {
            if is_cell {
                self.cells.push(register);
            } else if has_value {
                self.written.push(register);
            }
        }
    }
}

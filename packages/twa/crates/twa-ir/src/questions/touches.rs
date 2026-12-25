use crate::context::ContextId;
use crate::effect::{Effect, Writes};
use crate::graph::{BlockId, Constant, End, FunctionId, Instruction, Meaning, Nothing, Site, Step};
use crate::value::{Atom, Content, Links};
use crate::values::{Cell, Observer, Owner, Reached, Spot, View};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fixed {
    Constant(Constant),
    EmptyList,
}

#[derive(Clone, Debug, Default)]
pub struct Touch {
    pub read: BTreeSet<Cell>,
    pub written: Option<Reached>,
    pub fixed: Option<Fixed>,
    pub stored: BTreeSet<Site>,
    pub given: BTreeSet<Site>,
    pub changed: Option<Reached>,
    pub effect: Option<Effect>,
}

#[derive(Clone, Debug)]
pub struct Wait {
    pub sites: BTreeSet<Site>,
    pub is_of_routine: bool,
}

#[derive(Debug, Default)]
pub struct Touches {
    steps: BTreeMap<(ContextId, Site), Touch>,
    waits: BTreeMap<(ContextId, u32), Wait>,
}

impl Touches {
    pub fn follow(&mut self, links: &Links) {
        let mut known = BTreeMap::new();
        for touch in self.steps.values_mut() {
            let reached = [&mut touch.written, &mut touch.changed].into_iter().flatten().map(|reached| &mut reached.cells);
            for cells in reached.chain([&mut touch.read]) {
                let mut before = vec![];
                for cell in cells.iter() {
                    let Owner::Given(origin) = &cell.owner else { continue };
                    let all = known.entry(origin.clone()).or_insert_with(|| links.all_before(origin));
                    before.extend(all.iter().map(|origin| Cell { owner: Owner::Given(origin.clone()), key: cell.key.clone() }));
                }
                cells.extend(before);
            }
        }
    }

    pub fn at(&self, context: ContextId, site: Site) -> Option<&Touch> {
        self.steps.get(&(context, site))
    }

    pub fn of(&self, context: ContextId) -> impl Iterator<Item = &Touch> {
        let all = Site { function: FunctionId(0), block: 0, step: 0, part: 0 };

        self.steps.range((context, all)..).take_while(move |((own, _), _)| *own == context).map(|(_, touch)| touch)
    }

    pub fn wait(&self, context: ContextId, block: BlockId) -> Option<&Wait> {
        self.waits.get(&(context, u32::try_from(block).ok()?))
    }
}

impl Touch {
    fn accessing(mut reached: Vec<Reached>, access: Access) -> Self {
        let written = if access == Access::Write { reached.pop() } else { None };

        Self { read: reached.into_iter().flat_map(|reached| reached.cells).collect(), written, ..Self::default() }
    }

    pub fn reads(&self, cell: &Cell, step: &Step<Nothing>) -> bool {
        let is_given = matches!(&cell.owner, Owner::Object(site) if self.given.contains(site));

        self.read.iter().any(|read| read.can_be(cell)) || is_given && matches!(step.instruction, Instruction::Unknown { .. })
    }
}

impl Observer for Touches {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let given = || step.instruction.operands().into_iter().flat_map(|operand| places(&view.value(operand).content)).collect();
        let touch = match &step.instruction {
            Instruction::Load(place, _) | Instruction::Refer(place) => Touch::accessing(view.cells(place), Access::Read),
            Instruction::Store(place, value) | Instruction::Bind(place, value) => {
                let content = view.value(value).content;

                Touch { fixed: fixed(&content), stored: places(&content), ..Touch::accessing(view.cells(place), Access::Write) }
            }
            Instruction::Unset(place) => Touch::accessing(view.cells(place), Access::Write),
            Instruction::Compute(row, operands) if row.meaning == Meaning::Other => {
                let effect = view.effect(row, operands);
                let given = if effect.is_pure() { BTreeSet::new() } else { given() };
                let owner = operands.first().filter(|_| effect.writes != Writes::Nothing);
                let changed = owner.map(|owner| Reached::of(&view.value(owner), None));

                Touch { effect: Some(effect), given, changed, ..Touch::default() }
            }
            Instruction::Unknown { .. } => Touch { given: given(), ..Touch::default() },
            Instruction::Compute(..) | Instruction::New(_) | Instruction::Call(..) => return,
            Instruction::Late(late) => match *late {},
        };
        self.steps.insert((spot.context, spot.site), touch);
    }

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        if let End::Suspend { value, .. } = end {
            let content = view.value(value).content;
            let is_routine = |atom: &Atom| matches!(atom, Atom::Coroutine(_));
            let is_of_routine = !content.is_open() && !content.atoms().is_empty() && content.atoms().iter().all(is_routine);
            self.waits.insert((spot.context, spot.site.block), Wait { sites: places(&content), is_of_routine });
        }
    }
}

fn places(content: &Content) -> BTreeSet<Site> {
    content.atoms().iter().filter_map(Atom::place).collect()
}

fn fixed(content: &Content) -> Option<Fixed> {
    match (content.single(), content.array()) {
        (Some(Atom::Constant(constant)), _) => Some(Fixed::Constant(constant.clone())),
        (None, Some(shape)) if content.atoms().is_empty() && content.kinds().is_empty() && shape.is_empty() => Some(Fixed::EmptyList),
        _ => None,
    }
}

use super::frame::Held;
use super::generator::Generator;
pub use crate::value::Object;
use crate::value::{Array, Cell, Name, Slot, Value};
use indexmap::IndexMap;
use std::cell::{Cell as Flag, RefCell};
use std::collections::HashSet;
use std::fmt;
use std::rc::{Rc, Weak};
use twa_ir::graph::FunctionId;
use twa_php::declaration::{Attribute, ClassKind, Flags, Signature, Type};
use twa_php::index::class as index;
use twa_php::late::{Base, LatePlace, Routine};

pub type ClassId = usize;

pub struct Function {
    pub name: Name,
    pub id: FunctionId,
    pub routine: Rc<Routine>,
    pub signature: Rc<Signature>,
    pub flags: Flags,
    pub scope: Option<ClassId>,
    pub owner: Option<Name>,
    pub is_native: bool,
    pub statics: RefCell<IndexMap<Name, Cell>>,
}

pub struct Property {
    pub name: Name,
    pub flags: Flags,
    pub hint: Option<Type>,
    pub default: Option<FunctionId>,
    pub get: Option<Rc<Function>>,
    pub set: Option<Rc<Function>>,
    pub scope: ClassId,
    pub owner: Name,
    pub is_promoted: bool,
    pub is_virtual: bool,
}

pub enum Constant {
    Pending(Option<FunctionId>),
    Busy,
    Ready(Value),
}

pub struct ClassConstant {
    pub name: Name,
    pub flags: Flags,
    pub hint: Option<Type>,
    pub scope: ClassId,
    pub owner: Name,
    pub is_case: bool,
    pub attributes: Vec<Attribute>,
    pub is_warning: Flag<bool>,
    pub routine: Option<FunctionId>,
    pub state: RefCell<Constant>,
}

pub enum StaticState {
    Pending,
    Uninitialized,
    Ready(Cell),
}

#[derive(Clone)]
pub struct StaticProperty {
    pub property: Rc<Property>,
    pub state: Rc<RefCell<StaticState>>,
}

pub struct Class {
    pub id: ClassId,
    pub name: Name,
    pub linked: Rc<index::Class>,
    pub parent: Option<Rc<Class>>,
    pub interfaces: Vec<Rc<Class>>,
    pub constants: IndexMap<Name, Rc<ClassConstant>>,
    pub slots: Vec<Rc<Property>>,
    pub properties: IndexMap<Name, usize>,
    pub statics: IndexMap<Name, StaticProperty>,
    pub methods: IndexMap<Name, Rc<Function>>,
    pub defaults: RefCell<Option<Vec<Field>>>,
    pub is_checked: Flag<bool>,
}

#[derive(Clone, Debug)]
pub enum Field {
    Set(Slot),
    Uninitialized,
    Unset,
}

#[derive(Clone)]
pub enum Target {
    User(Rc<Function>),
    Library(Name),
    Magic(Rc<Function>, Name),
    Property { owner: Name, name: Name, is_set: bool },
    Nothing,
}

pub struct Closure {
    pub target: Target,
    pub this: Option<Object>,
    pub scope: Option<Rc<Class>>,
    pub late: Option<Rc<Class>>,
    pub captures: Vec<Held>,
    pub is_from_callable: bool,
}

#[derive(Default)]
pub enum Inner {
    #[default]
    None,
    Closure(Rc<Closure>),
    Generator(Rc<Generator>),
}

pub struct Instance {
    pub id: usize,
    pub class: Rc<Class>,
    pub fields: RefCell<Vec<Field>>,
    pub extra: RefCell<Array>,
    pub inner: RefCell<Inner>,
    pub guards: RefCell<HashSet<(Name, char)>>,
    pub is_destructed: Flag<bool>,
    pub is_locked: Flag<bool>,
    pub reopened: RefCell<Vec<usize>>,
}

#[derive(Default)]
struct Store {
    free: Vec<usize>,
    next: usize,
    doomed: Vec<Object>,
    alive: Vec<Weak<Instance>>,
    is_closed: bool,
    is_ending: bool,
}

impl Store {
    fn number(&mut self) -> usize {
        self.free.pop().filter(|_| !self.is_ending).unwrap_or_else(|| {
            self.next += 1;
            self.alive.push(Weak::new());

            self.next
        })
    }
}

pub struct Number(usize);

impl Number {
    pub fn take() -> Self {
        Self(STORE.with_borrow_mut(Store::number))
    }
}

impl Drop for Number {
    fn drop(&mut self) {
        let _ = STORE.try_with(|store| store.borrow_mut().free.push(self.0));
    }
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

impl fmt::Debug for Instance {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}#{}", self.class.name, self.id)
    }
}

impl Class {
    pub fn kind(&self) -> ClassKind {
        self.linked.declaration.kind
    }

    pub fn path(&self) -> Option<Name> {
        Some(self.linked.declaration.path.clone()).filter(|path| !path.is_empty())
    }

    pub fn relatives(&self) -> impl Iterator<Item = &Rc<Self>> {
        self.parent.iter().chain(&self.interfaces)
    }

    pub fn method(&self, name: &str) -> Option<&Rc<Function>> {
        self.methods.get(name)
    }

    pub fn is_a(&self, other: ClassId) -> bool {
        self.id == other || self.interfaces.iter().any(|interface| interface.id == other) || self.parent.as_ref().is_some_and(|parent| parent.is_a(other))
    }

    pub fn ancestor(&self, id: ClassId) -> Option<&Self> {
        if self.id == id { Some(self) } else { self.parent.as_ref().and_then(|parent| parent.ancestor(id)) }
    }

    pub fn is_named(&self, name: &str) -> bool {
        self.linked.has_ancestor(name)
    }
}

impl Closure {
    pub fn has_state(&self) -> bool {
        let Target::User(function) = &self.target else { return false };
        let is_variable = |capture: &twa_ir::graph::Parameter| Some(capture.slot) != function.routine.receiver;

        function.routine.captures.iter().any(is_variable) || function.has_statics()
    }
}

impl Function {
    fn has_base(&self, test: impl Fn(&Base) -> bool) -> bool {
        let steps = self.routine.blocks.iter().flat_map(|block| &block.steps);

        steps.flat_map(|step| step.instruction.places()).any(|place| test(&place.base))
    }

    pub fn has_statics(&self) -> bool {
        self.has_base(|base| matches!(base, Base::Late(LatePlace::Permanent(_))))
    }

    pub fn reaches_outside(&self) -> bool {
        !self.routine.captures.is_empty() || self.routine.receiver.is_some() || self.has_base(|base| !matches!(base, Base::Slot(_) | Base::Value(_)))
    }
}

impl Property {
    pub fn is_hooked(&self) -> bool {
        self.get.is_some() || self.set.is_some()
    }
}

pub fn title(name: &str) -> &str {
    name.split('\0').next().unwrap_or(name)
}

impl Instance {
    pub fn create(class: Rc<Class>, fields: Vec<Field>, inner: Inner) -> Object {
        let id = STORE.with_borrow_mut(Store::number);
        let object = Rc::new(Self {
            id,
            class,
            fields: RefCell::new(fields),
            extra: RefCell::default(),
            inner: RefCell::new(inner),
            guards: RefCell::default(),
            is_destructed: Flag::new(false),
            is_locked: Flag::new(false),
            reopened: RefCell::default(),
        });
        STORE.with_borrow_mut(|store| store.alive[id - 1] = Rc::downgrade(&object));

        object
    }

    pub fn closure(&self) -> Option<Rc<Closure>> {
        match &*self.inner.borrow() {
            Inner::Closure(closure) => Some(closure.clone()),
            _ => None,
        }
    }

    pub fn generator(&self) -> Option<Rc<Generator>> {
        match &*self.inner.borrow() {
            Inner::Generator(generator) => Some(generator.clone()),
            _ => None,
        }
    }

    pub fn needs_end(&self) -> bool {
        let is_generator = self.generator().is_some_and(|generator| generator.needs_end());

        !self.is_destructed.get() && (is_generator || self.class.method("__destruct").is_some())
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let is_closed = STORE.try_with(|store| store.borrow().is_closed).unwrap_or(true);
        if is_closed || !self.needs_end() {
            drop((self.fields.take(), self.extra.take(), self.inner.take()));
            let _ = STORE.try_with(|store| store.borrow_mut().free.push(self.id));

            return;
        }
        let again = Rc::new(Self {
            id: self.id,
            class: self.class.clone(),
            fields: RefCell::new(self.fields.take()),
            extra: RefCell::new(self.extra.take()),
            inner: RefCell::new(self.inner.take()),
            guards: RefCell::default(),
            is_destructed: Flag::new(true),
            is_locked: Flag::new(self.is_locked.get()),
            reopened: RefCell::default(),
        });
        let _ = STORE.try_with(|store| {
            let mut store = store.borrow_mut();
            store.alive[again.id - 1] = Rc::downgrade(&again);
            store.doomed.push(again);
        });
    }
}

pub fn reset() {
    STORE.with_borrow_mut(|store| store.is_closed = true);
    drop(doomed());
    STORE.set(Store::default());
}

pub fn is_doomed() -> bool {
    STORE.with_borrow(|store| !store.doomed.is_empty())
}

pub fn doomed() -> Vec<Object> {
    STORE.with_borrow_mut(|store| std::mem::take(&mut store.doomed))
}

pub fn keep_numbers() {
    STORE.with_borrow_mut(|store| store.is_ending = true);
}

pub fn alive_at(position: usize) -> Option<Option<Object>> {
    STORE.with_borrow(|store| store.alive.get(position).map(Weak::upgrade))
}

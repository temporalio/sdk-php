use super::super::classes;
use super::super::effects::{Class, function_class};
use super::super::elements::{has_handles, holds_objects, leaks};
use super::super::types::Types;
use super::declared::{Declared, Parameter, Signature};
use super::fact::{Fact, Gives, Objects};
use super::result::{Given, content};
use super::when::When;
use twa_ir::effect::{Effect, Outcome, Read, Throws, Writes};
use twa_ir::graph::Name;
use twa_ir::value::{Atom, Content};

const CONSTRUCTOR: &str = "::__construct";
const THROWABLE: &str = "Throwable";
const IMMUTABLE: &str = "DateTimeImmutable";
const QUIET_CLASSES: [&str; 5] = ["DateTimeInterface", "DateTimeZone", "DateInterval", THROWABLE, "ReflectionClass"];
const ENCODINGS: [&str; 2] = ["encoding", "encodings"];
const READS_OF_PROCESS: [Read; 3] = [Read::Environment, Read::TimeZone, Read::Setting];
const LOCALES: [&str; 3] = ["locale", "displayLocale", "defaultLocale"];

pub fn effect(signature: &Signature, fact: Option<&Fact>, class: Option<Class>, operands: &[Content]) -> Effect {
    let given = given(signature, operands);
    let Some(fact) = fact else { return classed(signature, class, &given, operands) };
    let reads = distinct(own_reads(Some(fact), class, &given).into_iter().chain(defaults(signature, &given)));
    let encoding = has_open_encoding(signature, &given).then_some(Read::Setting);
    let can_read = distinct(uncertain(fact, &given).into_iter().chain(encoding));
    let Some(mut classes) = raised(signature, fact, &given) else {
        return Effect { reads, can_read, is_assumed: false, ..Effect::unknown(with_more(signature.result.content(), fact.more)) };
    };
    classes.sort();
    classes.dedup();
    let result = content(fact.gives, &signature.result, &given);
    let result = with_more(result, fact.more);
    let callbacks: Vec<_> = callbacks(signature, fact, &given).collect();
    let is_leak = fact.objects == Objects::Kept || !callbacks.is_empty();
    let effect = if callbacks.is_empty() { Effect::pure(result) } else { Effect::calling(result, callbacks) };
    let is_writer = is_leak && given.arguments.iter().any(has_handles) && !is_only_callback(signature, fact, &given);
    let throws = match effect.throws {
        Throws::Nothing if !classes.is_empty() => Throws::Classes(classes),
        throws => throws,
    };

    Effect {
        returns: !is_nothing(&effect.result),
        throws: if is_writer && effect.calls { Throws::Any } else { throws },
        writes: match () {
            () if is_writer => Writes::Given,
            () if changes_receiver(signature, fact, &given) => Writes::First,
            () => Writes::Nothing,
        },
        reads,
        can_read,
        ..effect
    }
}

pub fn written(signature: &Signature, fact: Option<&Fact>, class: Option<Class>, position: usize, operands: &[Content]) -> Effect {
    let given = given(signature, operands);
    let gives = fact.map_or(Gives::Declared, |fact| fact.writes);
    let declared = Declared { types: signature.parameters[position].declared.types, classes: vec![] };
    let own = given.arguments.get(position).map(|own| own.keep(|part| Types::of(part).is_only(Types::ANY_OBJECT)));
    let mut result = content(gives, &declared, &given);
    if declared.types.has(Types::OBJECT) {
        result.join(&own.unwrap_or_default(), &mut vec![]);
    }

    let reads = own_reads(fact, class, &given).into_iter().filter(|read| READS_OF_PROCESS.contains(read)).collect();

    Effect { reads, ..Effect::pure(result) }
}

fn own_reads(fact: Option<&Fact>, class: Option<Class>, given: &Given) -> Vec<Read> {
    match (fact, class) {
        (Some(fact), _) => fact.reads.iter().filter(|(when, _)| when.is_possible(given.arguments)).map(|(_, read)| *read).collect(),
        (None, Some(Class::Reads(reads))) => reads.to_vec(),
        (None, Some(Class::NotKnown(_)) | None) => vec![],
    }
}

fn given<'a>(signature: &Signature, operands: &'a [Content]) -> Given<'a> {
    let first = usize::from(signature.has_receiver()).min(operands.len());

    Given { receiver: operands[..first].first(), arguments: trimmed(&operands[first..]) }
}

fn trimmed(arguments: &[Content]) -> &[Content] {
    let is_given = |argument: &Content| !Types::of(argument).is_only(Types::ABSENT);
    let length = arguments.iter().rposition(is_given).map_or(0, |last| last + 1);

    &arguments[..length]
}

fn classed(signature: &Signature, class: Option<Class>, given: &Given, operands: &[Content]) -> Effect {
    let unknown = Effect { returns: signature.result.can_return(), ..Effect::unknown(signature.result.content()) };
    if !matches!(class, Some(Class::Reads(_))) {
        return unknown;
    }
    let reads = distinct(own_reads(None, class, given).into_iter().chain(defaults(signature, given)));
    let writes = if operands.iter().any(leaks) { Writes::Given } else { Writes::Nothing };

    Effect { reads, writes, is_assumed: false, ..unknown }
}

fn raised(signature: &Signature, fact: &Fact, given: &Given) -> Option<Vec<Name>> {
    let mut raised: Vec<Name> = vec![];
    if given.receiver.is_some_and(|receiver| !Types::of(receiver).is_only(Types::ANY_OBJECT)) {
        raised.push("Error".into());
    }
    if signature.miscounted(given.arguments) || fact.last_callbacks > 0 && given.arguments.len() <= fact.last_callbacks {
        if signature.is_of_library() {
            return None;
        }
        raised.push("ArgumentCountError".into());
    }
    for (position, argument) in given.arguments.iter().enumerate() {
        let Some(parameter) = signature.parameter(position) else { break };
        let is_callback = signature.is_callback(fact, position, given.arguments.len());
        if !is_callback && can_run_code(argument, parameter, fact) {
            return None;
        }
        let is_accepted = match fact.last_callbacks {
            0 => is_callback && argument.is_known_callable() || accepts(parameter, argument),
            _ if is_callback => argument.is_known_callable(),
            _ => Types::of(argument).is_only(Types::ARRAY),
        };
        if !is_accepted {
            if signature.is_of_library() {
                return None;
            }
            raised.push("TypeError".into());
        }
    }
    let conditions = fact.raises?;
    raised.extend(conditions.iter().filter(|(when, _)| when.is_possible(given.arguments)).map(|(_, class)| (*class).into()));

    Some(raised)
}

fn accepts(parameter: &Parameter, argument: &Content) -> bool {
    let is_absent_optional = Types::of(argument).is_only(Types::ABSENT) && parameter.is_optional;

    is_absent_optional || parameter.declared.accepts(&argument.keep(|part| !(parameter.is_optional && Types::of(part) == Types::ABSENT)))
}

fn can_run_code(argument: &Content, parameter: &Parameter, fact: &Fact) -> bool {
    let declared = &parameter.declared;
    let is_mixed = declared.types.has(Types::OBJECT);
    let has_loud_object =
        !argument.keep(|part| Types::of(part).is_only(Types::ANY_OBJECT) && (is_mixed || !is_quiet(part, declared.types.has(Types::TEXT)))).is_nothing();
    let is_converted = !declared.types.has(Types::OBJECT) && (declared.types.has(Types::TEXT) || !declared.classes.is_empty());

    has_loud_object && (is_converted || fact.objects == Objects::Used && declared.types.has(Types::OBJECT))
        || fact.objects == Objects::Used && holds_objects(argument)
}

fn uncertain(fact: &Fact, given: &Given) -> Vec<Read> {
    let is_certain = |read: Read| fact.reads.iter().any(|(when, own)| *own == read && when.is_certain(given.arguments));
    let mut reads: Vec<_> = fact.reads.iter().filter(|(when, read)| when.is_possible(given.arguments) && !is_certain(*read)).map(|(_, read)| *read).collect();
    reads.dedup();

    reads
}

fn distinct(all: impl Iterator<Item = Read>) -> Vec<Read> {
    let mut reads = vec![];
    for read in all {
        if !reads.contains(&read) {
            reads.push(read);
        }
    }

    reads
}

fn defaults(signature: &Signature, given: &Given) -> impl Iterator<Item = Read> {
    let locales = signature.parameters.iter().enumerate().filter(|(_, parameter)| !signature.is_of_library() && LOCALES.contains(&parameter.name));
    let locales: Vec<_> = locales.map(|(position, _)| When::NoLocale(position)).collect();
    let is_open = has_open_encoding(signature, given) || locales.iter().any(|when| when.is_possible(given.arguments));
    let is_missing = locales.iter().any(|when| when.is_certain(given.arguments));

    is_open.then_some(Read::Setting).into_iter().chain(is_missing.then_some(Read::Environment))
}

fn has_open_encoding(signature: &Signature, given: &Given) -> bool {
    let is_open = |position: usize| given.arguments.get(position).is_none_or(|argument| Types::of(argument).has(Types::NOTHING));

    signature.parameters.iter().position(|parameter| ENCODINGS.contains(&parameter.name)).is_some_and(is_open)
}

fn is_quiet(part: &Content, is_text: bool) -> bool {
    let is_quiet = |class: &str| QUIET_CLASSES.iter().any(|quiet| classes::is_a(class, quiet));
    let is_quiet_atom = |atom: &Atom| matches!(atom, Atom::Object(_, class) if is_quiet(class) && !(is_text && classes::is_a(class, THROWABLE)));
    let has_quiet_classes = part.classes().is_empty() || !is_text && part.classes().iter().all(|class| is_quiet(class));

    !part.is_nothing() && part.kinds().is_empty() && has_quiet_classes && part.atoms().iter().all(is_quiet_atom)
}

fn callbacks<'a>(signature: &Signature, fact: &Fact, given: &Given<'a>) -> impl Iterator<Item = &'a Content> {
    let is_callback = |position: usize| signature.is_callback(fact, position, given.arguments.len());

    given
        .arguments
        .iter()
        .enumerate()
        .filter(move |(position, argument)| is_callback(*position) && !Types::of(argument).is_only(Types::NOTHING))
        .map(|(_, argument)| argument)
}

fn changes_receiver(signature: &Signature, fact: &Fact, given: &Given) -> bool {
    match fact.gives {
        Gives::Receiver => true,
        Gives::ReceiverOrDeclared => !given.receiver.is_some_and(is_immutable),
        _ => signature.has_receiver() && signature.name.ends_with(CONSTRUCTOR),
    }
}

fn is_immutable(receiver: &Content) -> bool {
    let is_immutable = |class: &str| classes::is_a(class, IMMUTABLE);
    let is_immutable_atom = |atom: &Atom| matches!(atom, Atom::Object(_, class) if is_immutable(class));

    receiver.kinds().is_empty() && receiver.classes().iter().all(|class| is_immutable(class)) && receiver.atoms().iter().all(is_immutable_atom)
}

fn is_only_callback(signature: &Signature, fact: &Fact, given: &Given) -> bool {
    let is_callback = |position: usize| signature.is_callback(fact, position, given.arguments.len());

    given.arguments.iter().enumerate().all(|(position, argument)| is_callback(position) && argument.is_known_callable() || !has_handles(argument))
}

fn with_more(mut result: Content, more: Types) -> Content {
    result.join(&more.content(), &mut vec![]);

    result
}

fn is_nothing(result: &Outcome) -> bool {
    matches!(result, Outcome::Value(content) if content.is_nothing())
}

impl Signature {
    pub fn shortened(&self, most_arguments: usize) -> Self {
        Self { parameters: self.parameters.iter().take(most_arguments).cloned().collect(), ..self.clone() }
    }

    pub fn is_of_library(&self) -> bool {
        self.name.contains("::") && function_class(self.name).is_none()
    }

    pub fn is_callback(&self, fact: &Fact, position: usize, count: usize) -> bool {
        position + fact.last_callbacks >= count || self.parameter(position).is_some_and(|parameter| parameter.is_callback)
    }

    pub fn parameter(&self, position: usize) -> Option<&Parameter> {
        self.parameters.get(position).or_else(|| self.parameters.last().filter(|last| last.is_variadic))
    }

    fn miscounted(&self, arguments: &[Content]) -> bool {
        let can_be_absent = |position: usize| arguments.get(position).is_none_or(|argument| Types::of(argument).has(Types::ABSENT));
        let is_missing = self.parameters.iter().enumerate().any(|(position, parameter)| !parameter.is_optional && can_be_absent(position));

        is_missing || arguments.len() > self.parameters.len() && self.parameter(arguments.len() - 1).is_none()
    }
}

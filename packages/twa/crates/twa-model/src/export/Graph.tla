---- MODULE Graph ----
EXTENDS Values

Has(value, field) == SubSeq(ToString(value), 1, 1) = "[" /\ field \in DOMAIN value

ClassOf(s, value) ==
    IF Has(value, "object") THEN IF Has(s.heap[value.object], "class") THEN s.heap[value.object].class ELSE ""
    ELSE IF Has(value, "class") THEN value.class
    ELSE ""

KnownField(s, value, field) ==
    LET own == IF Has(value, "object") THEN s.heap[value.object] ELSE value IN
    IF Has(own, field) THEN own[field] ELSE Opaque

OwnField(name) == IF \E end \in {"", "_", "__"} : name = "class" \o end THEN name \o "_" ELSE name

Awaited(value) ==
    IF Has(value, "promise") THEN [kind |-> "promise", value |-> value.promise]
    ELSE IF Has(value, "scope") THEN [kind |-> "scope", value |-> value.scope]
    ELSE IF Has(value, "pc") THEN [kind |-> "generator", value |-> value]
    ELSE [kind |-> "value", value |-> value]

PromiseOf(s, value) == IF Has(value, "scope") THEN s.scopes[value.scope].promise ELSE value.promise

PromisesOf(s, values) == [i \in DOMAIN values |-> PromiseOf(s, values[i])]

Returned(s, value, given) ==
    IF Has(value, "promise") \/ Has(value, "scope") THEN [value |-> PromiseOf(s, value), follow |-> TRUE] ELSE [value |-> given, follow |-> FALSE]

Chosen(value) == [known |-> value /= Opaque, answer |-> IF value /= Opaque THEN value ELSE FALSE]

Guessed(value, index, given, Next(_)) ==
    IF value /= Opaque THEN Next(value)
    ELSE IF given[index] = BOOLEAN THEN [asks |-> index, value |-> FALSE]
    ELSE Next(TRUE \in given[index])

Given(closure) == IF "given" \in DOMAIN closure THEN closure.given ELSE <<>>

Outcome(closure, result) == IF "given" \in DOMAIN closure THEN result ELSE result.value

With(closure, name, value) == [closure EXCEPT !.vars = (name :> value) @@ @]

Kept(variables, names) == [name \in DOMAIN variables |-> IF name \in names THEN variables[name] ELSE Null]

Rested(s, c, variables) == [s EXCEPT !.scopes[c].vars = variables, !.scopes[c].error = Null]

Ended(s, c) == [s EXCEPT !.scopes[c].vars = <<>>, !.scopes[c].error = Null, !.scopes[c].pc = "", !.scopes[c].wait = [next |-> "", catch |-> "", into |-> ""]]

====

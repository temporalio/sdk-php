---- MODULE Sdk ----
EXTENDS Graph

OwnFields(s, value) == IF Has(value, "object") THEN s.heap[value.object] ELSE value

IsWholeNumber(value) == SubSeq(ToString(value), 1, 1) \in {"-", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"}

RECURSIVE OfInterval(_, _, _)
OfInterval(s, interval, field) ==
    LET own == OwnFields(s, interval) IN
    IF interval = Null THEN 0
    ELSE IF IsWholeNumber(interval) THEN IF field = "wholeSeconds" THEN interval ELSE 0
    ELSE IF Has(own, "interval") THEN OfInterval(s, own.interval, field)
    ELSE IF Has(own, field) THEN own[field]
    ELSE Opaque

WholeSeconds(s, interval) == OfInterval(s, interval, "wholeSeconds")

PartOfSecond(s, interval) == OfInterval(s, interval, "partOfSecond")

LargestCount(count, default) ==
    IF count = Opaque THEN 0
    ELSE IF count /= Null /\ count > 0 THEN count
    ELSE IF default = Null THEN 0
    ELSE default

MostSeconds == 2147482

Milliseconds(s, interval) ==
    LET own == OwnFields(s, interval)
        whole == WholeSeconds(s, interval)
        part == PartOfSecond(s, interval)
    IN IF Has(own, "class") /\ own.class = "DateInterval" THEN 0
       ELSE IF whole = Opaque \/ part = Opaque THEN Opaque
       ELSE IF whole \notin -MostSeconds..MostSeconds THEN Opaque
       ELSE whole * 1000 + part

Listed(items, types) ==
    IF items = <<>> THEN "none"
    ELSE IF \E i \in DOMAIN items : items[i] \in types THEN "thrown"
    ELSE IF \E i \in DOMAIN items : items[i] = Opaque THEN Opaque
    ELSE "other"

Limited(limits, types) == IF limits = <<>> THEN <<>> ELSE [limits EXCEPT ![Len(limits)] = Listed(@, types)]

NexusCancellation(name) == IF name = Null \/ name = Opaque \/ name = "Unspecified" THEN "WaitCompleted" ELSE name

NexusService(given, own) == IF given = Null \/ given = "" THEN own ELSE given

ListedPromises(s, promised, values) == IF Has(promised, "promise") THEN promised.promise ELSE PromisesOf(s, values)

KeysOf(array) == IF array = Opaque THEN <<>> ELSE [i \in DOMAIN array |-> array[i].key]

CaughtBy(class, classes) == {class} \cup (IF class \in DOMAIN classes THEN classes[class] ELSE {})

IsFree(s, mutex) == LET own == OwnFields(s, mutex) IN Has(own, "locked") /\ ~own.locked

Callback(closure, parameters) ==
    IF ~Has(closure, "pc") THEN Null
    ELSE [into |-> IF parameters = <<>> THEN "" ELSE parameters[1]] @@ closure

Taking(closure, parameters, values) ==
    LET Position(name) == CHOOSE i \in DOMAIN parameters : parameters[i] = name
        IsGiven(name) == \E i \in DOMAIN parameters : parameters[i] = name /\ i <= Len(values)
    IN [closure EXCEPT !.vars = [name \in DOMAIN @ |-> IF IsGiven(name) THEN values[Position(name)] ELSE @[name]]]

MessageName(message) == CHOOSE name \in DOMAIN message : TRUE

Messages(events) == {event.message : event \in events}

RECURSIVE Sequenced(_)
Sequenced(items) == IF items = {} THEN <<>> ELSE LET item == CHOOSE item \in items : TRUE IN <<item>> \o Sequenced(items \ {item})

Registered(closure, parameters, events, name) ==
    LET own == Sequenced(IF ~Has(closure, "pc") THEN {} ELSE {message \in Messages(events) : MessageName(message) = name})
    IN [i \in DOMAIN own |-> [message |-> own[i], closure |-> Taking(closure, parameters, own[i][name])]]

RegisteredForEach(closure, parameters, events) ==
    LET own == Sequenced(IF ~Has(closure, "pc") THEN {} ELSE Messages(events))
    IN [i \in DOMAIN own |-> [message |-> own[i], closure |-> Taking(closure, parameters, <<MessageName(own[i]), Opaque>>)]]

====

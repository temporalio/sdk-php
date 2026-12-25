VARIABLE turn

Runtime == INSTANCE WorkflowRuntime

Reduction == INSTANCE Reduction

Prepared(s) == s

Init ==
    /\ state = Runtime!Guessing(OwnState @@ Runtime!Initial)
    /\ batch = <<>>
    /\ turn = 0

Kinds(events) == SelectSeq([i \in 1..4 |-> [event |-> <<"start", "reply", "cancel", "lost">>[i]]], LAMBDA kind : Runtime!Holds(events, {kind.event}))

Told(events) == events

Deliver(events) ==
    LET runs == Runtime!Runs(state, events) IN
    \E index \in DOMAIN runs :
        /\ state' = Reduction!Small([runs[index] EXCEPT !.choices = <<>>])
        /\ batch' = Told(events \o runs[index].choices)
        /\ turn' = IF state' = state /\ batch' = batch THEN 1 - turn ELSE turn

Lose(id) ==
    \E permits \in Runtime!Permissions(state, id) :
        /\ state' = Reduction!Small(Runtime!Lose(state, id, permits))
        /\ batch' = Told(Runtime!Lost(state, id, permits))
        /\ turn' = turn

Idle == UNCHANGED <<state, batch, turn>>

Next ==
    \/ \E events \in Runtime!Batches(state) : Deliver(events)
    \/ \E id \in Runtime!Losable(state) : Lose(id)
    \/ Idle

Steps == <<state, batch, turn>>

CanDeliver == \E events \in Runtime!Batches(state) : ~Runtime!Holds(events, {"cancel"})

HasDelivered == ~Runtime!Holds(batch', {"cancel", "lost"})

CanServe == \E events \in Runtime!Batches(state) : Runtime!Holds(events, {"start", "reply"})

HasServed == Runtime!Holds(batch', {"start", "reply"})

Spec == Init /\ [][Next]_Steps /\ ([]<>~CanServe \/ []<><<HasServed>>_Steps)

BeforeTheBound == ~Cut(state)

NoErrorIsAssumed == state.assumed.error = ""

StateKey == state

Workflow == state.heap[1]

Status == state.status

WaitsForAMessage == Status = "running" /\ state.messages = MaxMessages /\ Signals \cup Updates /= {}

BeforeTheLastMessage == ~(WaitsForAMessage /\ ~CanDeliver)

Result == state.result

CompletedResult == IF Status = "completed" THEN {Result} ELSE {}

ContinuedArgument(index) == IF Status = "continued" /\ index < Len(Result) THEN {Result[index + 1]} ELSE {}

IsRecord(value) == SubSeq(ToString(value), 1, 1) = "["

IsListOfEntries(value) == SubSeq(ToString(value), 1, 1) = "<" /\ \A i \in DOMAIN value : IsRecord(value[i]) /\ DOMAIN value[i] = {"key", "value"}

Entries(value, key) ==
    IF IsRecord(value) THEN {value[field] : field \in {field \in DOMAIN value : ToString(field) = ToString(key)}}
    ELSE IF IsListOfEntries(value) THEN {value[i].value : i \in Positions(value, key)}
    ELSE {}

Found(values, key) == UNION {Entries(value, key) : value \in values}

RECURSIVE ContainsOpaque(_)
ContainsOpaque(value) ==
    IF value = Opaque THEN TRUE
    ELSE IF IsRecord(value) \/ SubSeq(ToString(value), 1, 1) = "<" THEN \E key \in DOMAIN value : ContainsOpaque(value[key])
    ELSE FALSE

Known(value, message) == IF ContainsOpaque(value) THEN Assert(FALSE, message) ELSE TRUE

Fitting(values, pattern, message) == Runtime!Fits(values, pattern) \/ (Len(values) = pattern.size /\ \E i \in DOMAIN pattern.fixed : ~Known(values[i], message))

IsNumber(value) == SubSeq(ToString(value), 1, 1) \in Digits

Only(values) == CHOOSE value \in values : TRUE

RECURSIVE Attempts(_)
Attempts(ids) == IF ids = {} THEN 0 ELSE LET id == CHOOSE id \in ids : TRUE IN state.operations[id].executed + Attempts(ids \ {id})

Executed(name) == Attempts({id \in DOMAIN state.operations : state.operations[id].name = name})

Recorded(s) == Runtime!Recorded(s)

StandardCanFinish == ~(Status \in {"completed", "failed", "cancelled", "continued"})

StandardFinishes == ([]<>~CanDeliver \/ []<><<HasDelivered>>_Steps) => (<>((Status \in {"completed", "failed", "cancelled", "continued"}) \/ Cut(state)) \/ <>[]WaitsForAMessage)

StandardNoOpenOperationAtTheEnd == ~((Status \in {"completed", "failed", "cancelled", "continued"}) /\ (\E id \in DOMAIN state.operations : state.operations[id].status = "open" /\ state.operations[id].kind /= "timer" /\ ~Runtime!IsDetached(state, id)))

StandardNoPhpError == Status /= "stuck" /\ state.phpError = Null

StandardHandlersFinishAtTheEnd == ~((Status \in {"completed", "failed", "cancelled", "continued"}) /\ HandlersAreInterrupted(state))

====

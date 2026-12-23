Runtime == INSTANCE WorkflowRuntime

Init ==
    /\ state = Runtime!Initial
    /\ batch = <<>>

Deliver(events) ==
    /\ state' = Runtime!Run(state, events)
    /\ batch' = events

Lose(id) ==
    /\ state' = Runtime!Lose(state, id)
    /\ batch' = <<[event |-> "lost", id |-> id]>>

Delivery == \E events \in Runtime!Batches(state) : ~Runtime!Holds(events, {"cancel"}) /\ Deliver(events)

Service == \E events \in Runtime!Batches(state) : Runtime!Holds(events, {"start", "reply"}) /\ Deliver(events)

Idle == UNCHANGED <<state, batch>>

Next ==
    \/ \E events \in Runtime!Batches(state) : Deliver(events)
    \/ \E id \in Runtime!Losable(state) : Lose(id)
    \/ Idle

Spec == Init /\ [][Next]_<<state, batch>> /\ WF_<<state, batch>>(Service)

BeforeTheBound == ~Cut(state)

StateKey == state

Workflow == state.heap[1]

Status == state.status

Result == state.result

CompletedResult == IF Status = "completed" THEN {Result} ELSE {}

ContinuedArgument(index) == IF Status = "continued" /\ index < Len(Result) THEN {Result[index + 1]} ELSE {}

IsRecord(value) == SubSeq(ToString(value), 1, 1) = "["

IsArray(value) == SubSeq(ToString(value), 1, 1) = "<" /\ \A i \in DOMAIN value : IsRecord(value[i]) /\ DOMAIN value[i] = {"key", "value"}

Entries(value, key) ==
    IF IsRecord(value) THEN {value[field] : field \in {field \in DOMAIN value : ToString(field) = ToString(key)}}
    ELSE IF IsArray(value) THEN {value[i].value : i \in Positions(value, key)}
    ELSE {}

Found(values, key) == UNION {Entries(value, key) : value \in values}

RECURSIVE HasOpaque(_)
HasOpaque(value) ==
    IF value = Opaque THEN TRUE
    ELSE IF IsRecord(value) \/ SubSeq(ToString(value), 1, 1) = "<" THEN \E key \in DOMAIN value : HasOpaque(value[key])
    ELSE FALSE

Known(value, message) == IF HasOpaque(value) THEN Assert(FALSE, message) ELSE TRUE

Fitting(values, pattern, message) == Runtime!Fits(values, pattern) \/ (Len(values) = pattern.size /\ \E i \in DOMAIN pattern.fixed : ~Known(values[i], message))

IsNumber(value) == SubSeq(ToString(value), 1, 1) \in Digits

Only(values) == CHOOSE value \in values : TRUE

RECURSIVE Attempts(_)
Attempts(ids) == IF ids = {} THEN 0 ELSE LET id == CHOOSE id \in ids : TRUE IN state.operations[id].executed + Attempts(ids \ {id})

Executed(name) == Attempts({id \in DOMAIN state.operations : state.operations[id].name = name})

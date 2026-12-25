VARIABLE turn

Runtime == INSTANCE WorkflowRuntime

Reduction == INSTANCE Reduction

Recorded(s) == Runtime!Recorded(s)

Init ==
    /\ state = Runtime!Guessing(Watched @@ OwnState @@ Runtime!Initial)
    /\ batch = <<>>
    /\ turn = 0

Kinds(events) == SelectSeq([i \in 1..4 |-> [event |-> <<"start", "reply", "cancel", "lost">>[i]]], LAMBDA kind : Runtime!Holds(events, {kind.event}))

Told(events) == events

Deliver(events) ==
    LET runs == Runtime!Runs(state, events) IN
    \E index \in DOMAIN runs :
        /\ state' = Reduction!Small([runs[index] EXCEPT !.choices = <<>>])
        /\ batch' = Told(events \o Runtime!Suppositions(state, events) \o runs[index].choices)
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

NoCommandIsAssumed == state.assumed.command = ""

NoWaitIsAssumed == state.assumed.wait = ""

NoDataIsMadeUp == state.guessed \cap {"count", "text"} = {}

StateKey == state

Status == state.status

IsFinished == Status \in {"completed", "failed", "cancelled", "continued"}

WaitsForAMessage == Status = "running" /\ state.messages = MaxMessages /\ Signals \cup Updates /= {}

BeforeTheLastMessage == ~(WaitsForAMessage /\ ~CanDeliver)

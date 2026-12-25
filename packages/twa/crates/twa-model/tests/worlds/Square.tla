---- MODULE Square ----
EXTENDS Model

Pass == INSTANCE Pass

NewOperation(m, id) == m[4000000 + id]

NewEvent(m, event) ==
    IF event.event = "reply" THEN [field \in DOMAIN event \cap {"need"} |-> event[field]] @@ Runtime!Reply(NewOperation(m, event.id), event.ok, Pass!Moved_value(m, Runtime!ReplyValue(event))) ELSE event

NewBatch(m, events) == [i \in DOMAIN events |-> NewEvent(m, events[i])]

WithoutChoices(s) == [s EXCEPT !.choices = <<>>]

SameNumber(m, small, real, done) == IF real <= state.nextId THEN done = NewOperation(m, real) ELSE done - small.nextId = real - state.nextId

SameField(m, small, name, real, done) ==
    CASE name \in {"id", "child", "start"} -> SameNumber(m, small, real, done)
      [] name = "ids" -> \A i \in DOMAIN real : SameNumber(m, small, real[i], done[i])
      [] name \in {"result", "failure", "value"} -> TRUE
      [] OTHER -> ToString(done) = ToString(real)

SameCommand(m, small, real, done) == DOMAIN real = DOMAIN done /\ \A name \in DOMAIN real : SameField(m, small, name, real[name], done[name])

SameCommands(m, small, real, done) ==
    /\ [i \in DOMAIN real |-> Len(real[i])] = [i \in DOMAIN done |-> Len(done[i])]
    /\ \A i \in DOMAIN real : \A j \in DOMAIN real[i] : SameCommand(m, small, real[i][j], done[i][j])

SameState(real, done) == Pass!Small(WithoutChoices(real)) = Pass!Small(WithoutChoices(done))

SameRun(m, small, events) ==
    \A reals \in {Runtime!Runs(state, events)} : \A dones \in {Runtime!Runs(small, NewBatch(m, events))} :
        /\ Assert(Len(reals) = Len(dones), "The choices differ.")
        /\ \A i \in DOMAIN reals :
               /\ Assert(reals[i].choices = dones[i].choices, "The choices differ.")
               /\ Assert(SameCommands(m, small, reals[i].commands, dones[i].commands), "The commands differ.")
               /\ Assert(SameState(reals[i], dones[i]), "The states differ.")

OpenRecords(s) == {[name |-> s.operations[id].name, kind |-> s.operations[id].kind, detached |-> Runtime!IsDetached(s, id)] :
                       id \in {id \in DOMAIN s.operations : s.operations[id].status = "open" /\ s.operations[id].kind /= "timer"}}

Dropped(s) == s.status \in {"completed", "continued"} /\ \E i \in DOMAIN s.awaits : ~Runtime!IsYielded(s, s.awaits[i].promise)

FactsOf(s) ==
    [status |-> s.status, fails |-> s.phpError /= Null, assumed |-> s.assumed, dropped |-> Dropped(s), interrupted |-> HandlersAreInterrupted(s),
     open |-> IF Runtime!Closed(s) THEN OpenRecords(s) ELSE {}, rejected |-> IF "rejected" \in DOMAIN s THEN s.rejected ELSE ""]

StartedNames == {state.operations[id].name : id \in {id \in DOMAIN state.operations : Runtime!IsNew(state, id)}} \ {""}

SameFacts ==
    \A small \in {Pass!Small(state)} :
        /\ FactsOf(small) = FactsOf(state)
        /\ StartedNames \subseteq {small.operations[id].name : id \in DOMAIN small.operations}

SameBatches ==
    Cut(state) \/ \A m \in {Pass!Numbers(state)} :
        Runtime!Batches(Pass!Small(state)) = {NewBatch(m, events) : events \in Runtime!Batches(state)}

SameRuns ==
    \A m \in {Pass!Numbers(state)} : \A small \in {Pass!Small(state)} : \A events \in Runtime!Batches(state) : SameRun(m, small, events)

====

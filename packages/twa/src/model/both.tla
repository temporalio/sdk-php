VARIABLES real, names

BothVariables == <<state, batch, real, names>>

BothInit ==
    /\ Init
    /\ real = PlainStart
    /\ names = <<>>

SameCommands(after, done) ==
    LET number(n) == IF n = 0 THEN 0 ELSE IF n > state.nextId THEN n - state.nextId + real.nextId ELSE names[n]
        m == [operation |-> [n \in 1..after.nextId |-> IF n > state.nextId THEN number(n) ELSE IF n \in DOMAIN names THEN names[n] ELSE 0]]
        field(name, value) == CASE name \in {"id", "child", "start"} -> number(value)
                                [] name = "ids" -> [i \in DOMAIN value |-> number(value[i])]
                                [] OTHER -> Runtime!Moved(m, value)
        renamed(command) == [name \in DOMAIN command |-> field(name, command[name])]
    IN /\ done.commands = [i \in DOMAIN after.commands |-> [j \in DOMAIN after.commands[i] |-> renamed(after.commands[i][j])]]
       /\ done.result = Runtime!Moved(m, after.result)
       /\ done.phpError = Runtime!Moved(m, after.phpError)

BothMoving(events) ==
    LET afters == Runtime!Outcomes(state, events)
        given == Runtime!RealEvents(names, events, real.messages)
        dones == Runtime!Outcomes(real, given)
    IN /\ Assert(Len(afters) = Len(dones), "The choices differ.")
       /\ \E i \in DOMAIN afters :
              LET after == afters[i]
                  done == dones[i]
              IN /\ Assert(SameCommands(after, done), "The commands differ.")
                 /\ Assert(Runtime!Choices(after) = Runtime!Choices(done), "The choices differ.")
                 /\ state' = Runtime!Clean(state, after)
                 /\ batch' = given \o Runtime!Choices(done)
                 /\ real' = Runtime!Unchosen(Runtime!Recounted(done))
                 /\ names' = Runtime!NextNames(names, state, after, real.nextId)

Both == BothInit /\ [][(\E events \in Runtime!Batches(state) : BothMoving(events)) \/ UNCHANGED BothVariables]_BothVariables

OpenNames(s) == {s.operations[id].name : id \in {id \in DOMAIN s.operations : s.operations[id].status = "open" /\ s.operations[id].kind /= "timer" /\ ~Runtime!IsDetached(s, id)}}

LateFacts(s) == [field \in DOMAIN s \cap {"rejected", "uncompensated"} |-> s[field]]

Unyielded(s) == s.status \in {"completed", "continued"} /\ \E i \in DOMAIN s.awaits : ~Runtime!IsYielded(s, s.awaits[i].promise)

Handles(s) == "rejected" \in DOMAIN s /\ ~Runtime!Closed(s) /\ Runtime!HandlesCancellation(s)

SameLateFacts == LateFacts(real) = LateFacts(state) /\ Unyielded(real) = Unyielded(state) /\ Handles(real) = Handles(state)

SameGuesses == Choosing => real.guessed = state.guessed /\ real.cut = state.cut

SameFacts == real.status = state.status /\ real.assumed = state.assumed /\ SameGuesses /\ SameLateFacts /\ HandlersAreInterrupted(real) = HandlersAreInterrupted(state) /\ (Runtime!Closed(real) => OpenNames(real) = OpenNames(state))

SameBatches == Runtime!Batches(real) = {Runtime!RealEvents(names, events, real.messages) : events \in Runtime!Batches(state)}

SameState == real.status = "new" \/ Runtime!Clean([nextId |-> real.nextId], Runtime!Timed(real)) = state

Short == TLCGet("level") <= 8

---- MODULE Server ----
EXTENDS Values

CONSTANTS Results(_), Errors(_, _), LostErrors(_, _), Tuples, Signals, Updates, MaxMessages, Cancellable, LostAttempts, Details, Cut(_)

ServerInitial ==
    [operations |-> <<>>, live |-> {}, commands |-> <<>>, status |-> "new", result |-> Null, messages |-> 0, cancelRequested |-> FALSE, lost |-> 0]

Done(state, value) == [state |-> state, ok |-> TRUE, value |-> value]

Thrown(state, value) == [state |-> state, ok |-> FALSE, value |-> value]

Omit(function, key) == [k \in DOMAIN function \ {key} |-> function[k]]

Fits(values, pattern) == Len(values) = pattern.size /\ \A i \in DOMAIN pattern.fixed : Same(values[i], pattern.fixed[i])

Matches(message, pattern) == pattern.name \in DOMAIN message /\ (pattern.size < 0 \/ Fits(message[pattern.name], pattern))

NameOf(message) == CHOOSE name \in DOMAIN message : TRUE

Canceled(message) == Throwable("CanceledFailure", message, Null)

Wrapped(class, previous) == Throwable(class, "", previous)

NexusFailure(message, previous) == Throwable("NexusOperationFailure", message, previous)

Unsuccessful(previous) == NexusFailure("nexus operation completed unsuccessfully", previous)

Reply(id, ok, value) ==
    IF ok THEN [event |-> "reply", id |-> id, ok |-> TRUE, value |-> (id :> value)]
    ELSE [event |-> "reply", id |-> id, ok |-> FALSE, error |-> (id :> value)]

ReplyValue(reply) == IF reply.ok THEN reply.value[reply.id] ELSE reply.error[reply.id]

Described(command, operation) == [field \in DOMAIN operation \cap {"limits", "place"} |-> operation[field]] @@ command

Operation(command, kind) == Described([kind |-> kind, name |-> IF "name" \in DOMAIN command THEN command.name ELSE "", args |-> IF "args" \in DOMAIN command THEN command.args ELSE <<>>,
                             wait |-> IF "wait" \in DOMAIN command THEN command.wait ELSE FALSE, status |-> "open", cancelled |-> FALSE, executed |-> 0,
                             attempts |-> IF "attempts" \in DOMAIN command THEN command.attempts ELSE 0, limit |-> IF "limit" \in DOMAIN command THEN command.limit ELSE <<>>]
                            @@ (IF "activityId" \in Details /\ "activityId" \in DOMAIN command THEN [activityId |-> command.activityId]
                                ELSE IF kind = "childSignal" THEN IF "child" \in DOMAIN command THEN [child |-> command.child] ELSE [workflow |-> command.workflow]
                                ELSE IF "abandoned" \in DOMAIN command THEN [abandoned |-> TRUE] ELSE <<>>), command)

Track(s, command, kind) == [s EXCEPT !.operations = (command.id :> Operation(command, kind)) @@ @, !.live = @ \cup {command.id}]

IsNew(s, id) == \E i \in DOMAIN s.commands : \E j \in DOMAIN s.commands[i] : "id" \in DOMAIN s.commands[i][j] /\ s.commands[i][j].id = id

Stopped(s, id) == [s EXCEPT !.operations[id].status = "cancelled", !.operations[id].cancelled = TRUE, !.live = @ \ {id}]

AskedToStop(s, id) == [s EXCEPT !.operations[id].cancelled = TRUE]

End(s, status, result) == [s EXCEPT !.status = status, !.result = result]

Concluded(s, command, success, failure) ==
    [s EXCEPT !.updates[command.update] = [@ EXCEPT !.status = IF "failure" \in DOMAIN command THEN failure ELSE success,
                                                    !.result = IF "result" \in DOMAIN command THEN command.result ELSE Null]]

KnownDuration(command) == command.seconds /= Opaque /\ command.milliseconds /= Opaque

OrderedTimers(s) == {id \in s.live : "overtakes" \in DOMAIN s.operations[id]}

IsNotLonger(a, b, seconds) == a.seconds < b.seconds - seconds \/ (a.seconds = b.seconds - seconds /\ a.milliseconds <= b.milliseconds)

TrackTimer(s, command) ==
    LET overtaken == {id \in OrderedTimers(s) : IsNew(s, id) /\ IsNotLonger(command, s.operations[id], 1)}
        order == [seconds |-> command.seconds, milliseconds |-> command.milliseconds, overtakes |-> overtaken]
    IN [Track(s, command, "timer") EXCEPT !.operations[command.id] = order @@ @]

Serve(s, command) ==
    CASE command.command = "ExecuteActivity" -> Track(s, command, "activity")
      [] command.command = "ExecuteLocalActivity" -> Track(s, command, "localActivity")
      [] command.command = "NewTimer" -> IF KnownDuration(command) THEN TrackTimer(s, command) ELSE Track(s, command, "timer")
      [] command.command = "ExecuteChildWorkflow" -> Track(s, command, "child")
      [] command.command = "SignalExternalWorkflow" -> Track(s, command, "childSignal")
      [] command.command = "CancelExternalWorkflow" -> Track(s, command, "externalCancel")
      [] command.command = "UpdateValidated" /\ "updates" \in DOMAIN s -> Concluded(s, command, "accepted", "rejected")
      [] command.command = "UpdateCompleted" /\ "updates" \in DOMAIN s -> Concluded(s, command, "completed", "failed")
      [] OTHER -> s

Answer(s, event) ==
    IF event.event /= "reply" THEN s
    ELSE [s EXCEPT !.operations[event.id].status = IF event.ok THEN "completed" ELSE "failed", !.live = @ \ {event.id},
                   !.operations[event.id].executed = IF event.ok THEN @ + 1 ELSE @]

RECURSIVE AnswerEach(_, _)
AnswerEach(s, events) == IF events = <<>> THEN s ELSE AnswerEach(Answer(s, Head(events)), Tail(events))

IsMessage(event) == event.event \in {"signal", "update"}

Messages(events) == Len(SelectSeq(events, IsMessage))

Arrived(events) == {events[i].message : i \in {i \in 1..Len(events) : IsMessage(events[i])}}

Holds(events, kinds) == \E i \in 1..Len(events) : events[i].event \in kinds

Count(received, events) ==
    [label \in DOMAIN received |->
        [received[label] EXCEPT !.count = @ + Len(SelectSeq(events, LAMBDA event : IsMessage(event) /\ Matches(event.message, received[label].pattern)))]]

Logged(updates, events) ==
    LET positions == {i \in 1..Len(events) : events[i].event = "update"}
    IN IF positions = {} THEN updates
       ELSE [id \in {events[i].update : i \in positions} |->
                [message |-> events[CHOOSE i \in positions : events[i].update = id].message, status |-> "received", result |-> Null]] @@ updates

Received(s, events) ==
    LET received == [AnswerEach(s, events) EXCEPT !.commands = <<>>, !.status = "running", !.messages = @ + Messages(events),
                                                  !.cancelRequested = @ \/ Holds(events, {"cancel"})]
        arrived == IF "arrived" \in DOMAIN s THEN [received EXCEPT !.arrived = @ \cup Arrived(events)] ELSE received
        counted == IF "received" \in DOMAIN s THEN [arrived EXCEPT !.received = Count(@, events)] ELSE arrived
    IN IF "updates" \in DOMAIN s THEN [counted EXCEPT !.updates = Logged(@, events)] ELSE counted

Permissions(s, id) == IF s.operations[id].limit = <<>> THEN {TRUE} ELSE BOOLEAN

Lose(s, id, permits) ==
    LET lost == [s EXCEPT !.operations[id].executed = @ + 1, !.lost = @ + 1, !.commands = <<>>] IN
    IF s.operations[id].limit = <<>> THEN lost
    ELSE [lost EXCEPT !.guessed = TRUE, !.operations[id].attempts = IF permits THEN @ ELSE lost.operations[id].executed]

Lost(s, id, permits) == <<[event |-> "lost", id |-> id]>> \o [i \in DOMAIN s.operations[id].limit |-> [answer |-> permits] @@ s.operations[id].limit[i]]

HasAttempt(operation) == operation.attempts = 0 \/ operation.executed < operation.attempts

Limits(operation) == IF "limits" \in DOMAIN operation THEN operation.limits ELSE 0

ErrorsOf(operation) == Errors(operation.name, Limits(operation))

ActivityReplies(id, operation) ==
    IF ~HasAttempt(operation) THEN {Reply(id, FALSE, Wrapped("ActivityFailure", error)) : error \in LostErrors(operation.name, Limits(operation))}
    ELSE {Reply(id, TRUE, value) : value \in Results(operation.name)}
         \cup {Reply(id, FALSE, Wrapped("ActivityFailure", error)) : error \in ErrorsOf(operation) \cup (IF operation.cancelled THEN {Canceled("")} ELSE {})}

Answers(id, name, operation) == {Reply(id, TRUE, Null)} \cup {Reply(id, FALSE, error) : error \in Errors(name, Limits(operation))}

StartErrors(operation) == {error \in ErrorsOf(operation) : error.class = "ApplicationFailure" /\ error.message = "child workflow execution already started"}

ChildReplies(id, operation) ==
    {Reply(id, TRUE, value) : value \in Results(operation.name)}
    \cup {Reply(id, FALSE, Wrapped("ChildWorkflowFailure", error)) :
          error \in (ErrorsOf(operation) \ StartErrors(operation)) \cup (IF operation.cancelled THEN {Canceled("")} ELSE {})}

NexusReplies(id, operation) ==
    {Reply(id, TRUE, value) : value \in Results(operation.name)}
    \cup {Reply(id, FALSE, Unsuccessful(error)) : error \in ErrorsOf(operation) \cup (IF operation.cancelled THEN {Canceled("")} ELSE {})}
    \cup (IF operation.cancelled /\ operation.cancellation = "WaitRequested" THEN {Reply(id, FALSE, Canceled("canceled"))} ELSE {})

OperationReplies(s, id) ==
    LET operation == s.operations[id] IN
    CASE operation.kind = "activity" -> ActivityReplies(id, operation)
      [] operation.kind = "localActivity" -> {Reply(id, TRUE, value) : value \in Results(operation.name)}
                                             \cup {Reply(id, FALSE, error) : error \in ErrorsOf(operation)}
      [] operation.kind = "child" -> ChildReplies(id, operation)
      [] operation.kind = "childSignal" -> Answers(id, operation.name, operation)
      [] operation.kind = "externalCancel" -> Answers(id, "CancelExternalWorkflow", operation)
      [] operation.kind = "nexus" -> NexusReplies(id, operation)
      [] OTHER -> {Reply(id, TRUE, <<>>)}

Named(operation, error) ==
    LET names == CASE error.class = "ActivityFailure" -> [activityType |-> operation.name, activityId |-> IF "activityId" \in DOMAIN operation THEN operation.activityId ELSE Opaque]
                   [] error.class = "ChildWorkflowFailure" -> [workflowType |-> operation.name]
                   [] OTHER -> <<>>
        asked == DOMAIN names \cap Details
    IN IF asked = {} THEN error ELSE [name \in asked |-> names[name]] @@ error

NamedReplies(s, id, replies) ==
    IF Details = {} THEN replies ELSE {IF reply.ok THEN reply ELSE [reply EXCEPT !.error[id] = Named(s.operations[id], @)] : reply \in replies}

Closed(s) == s.status \notin {"new", "running"}

Losable(s) ==
    IF Closed(s) \/ Cut(s) \/ s.lost >= LostAttempts THEN {}
    ELSE {id \in s.live : s.operations[id].kind \in {"activity", "localActivity"} /\ HasAttempt(s.operations[id])}

UpdateId(number) == "update-" \o ToString(number)

FiresFirst(s, a, b) == IF a < b THEN IsNotLonger(s.operations[a], s.operations[b], 0) ELSE b \in s.operations[a].overtakes

IsAnswered(events, id) == \E i \in 1..Len(events) : events[i].event = "reply" /\ events[i].id = id

IsTooEarly(s, events, id) ==
    LET timers == OrderedTimers(s) IN id \in timers /\ \E other \in timers \ {id} : ~IsAnswered(events, other) /\ FiresFirst(s, other, id)

Possible(s, events, replies) ==
    LET number == s.messages + Messages(events) + 1
        Deliverable(messages) ==
            IF number <= MaxMessages THEN messages
            ELSE IF "arrived" \in DOMAIN s THEN {message \in messages : message.message \notin s.arrived \cup Arrived(events)}
            ELSE {}
        IsLocal(event) == event.event = "reply" /\ s.operations[event.id].kind = "localActivity"
    IN IF \E i \in DOMAIN events : IsLocal(events[i]) THEN {}
       ELSE Deliverable(Signals) \cup {[update |-> UpdateId(number)] @@ update : update \in Deliverable(Updates)}
            \cup (IF Cancellable /\ ~s.cancelRequested /\ ~Holds(events, {"cancel"}) THEN {[event |-> "cancel"]} ELSE {})
            \cup {reply \in replies : (IsLocal(reply) => events = <<>>) /\ ~IsAnswered(events, reply.id) /\ ~IsTooEarly(s, events, reply.id)}

Started == IF Tuples = {} THEN {[event |-> "start"]} ELSE {[event |-> "start", arguments |-> name] : name \in Tuples}

====

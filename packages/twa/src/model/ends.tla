FailedReply(events) == \E i \in DOMAIN events : events[i].event = "reply" /\ ~events[i].ok

RepliedIds(events) == {events[i].id : i \in {i \in DOMAIN events : events[i].event = "reply"}}

LuckyIds(batches) == UNION {RepliedIds(events) : events \in {events \in batches : ~FailedReply(events)}}

IsUnluckyFailure(events, lucky) == FailedReply(events) /\ RepliedIds(events) \cap lucky /= {}

HasMessage(events) == Runtime!Messages(events) > 0

Moving(events) ==
    LET runs == Runtime!Outcomes(state, events) IN
    \E i \in DOMAIN runs :
        /\ LET after == Runtime!Clean(state, runs[i]) IN state' = IF RenewsMessages THEN Runtime!Renewed(after) ELSE after
        /\ batch' = events \o Runtime!Choices(runs[i])

Answering ==
    LET batches == Runtime!Batches(state)
        lucky == LuckyIds(batches)
    IN
    \E events \in batches : ~HasMessage(events) /\ ~IsUnluckyFailure(events, lucky) /\ Moving(events)

Failing ==
    LET batches == Runtime!Batches(state)
        lucky == LuckyIds(batches)
    IN
    \E events \in batches : IsUnluckyFailure(events, lucky) /\ Moving(events)

Messaging ==
    LET batches == Runtime!Batches(state)
        lucky == LuckyIds(batches)
    IN
    Signals \cup Updates /= {} /\ \E events \in batches : HasMessage(events) /\ ~IsUnluckyFailure(events, lucky) /\ Moving(events)

Cancelling == ~Cut(state) /\ Status = "running" /\ ~state.cancelRequested /\ Moving(<<[event |-> "cancel"]>>)

Finished == Status \in {"completed", "failed", "cancelled", "continued"} /\ UNCHANGED <<state, batch>>

Waiting == ~Cut(state) /\ Status = "running" /\ Signals \cup Updates /= {} /\ state.live = {} /\ UNCHANGED <<state, batch>>

Exhausted == ~Cut(state) /\ Status = "running" /\ Signals \cup Updates /= {} /\ state.messages = MaxMessages /\ UNCHANGED <<state, batch>>

Stopped == Cut(state) /\ UNCHANGED <<state, batch>>

Guessed == Choosing /\ state.guessed /\ UNCHANGED <<state, batch>>

EndsNext == Answering \/ Failing \/ Messaging \/ Finished \/ Waiting \/ Exhausted \/ Stopped \/ Guessed \/ Idle

Ends == Init /\ [][EndsNext]_<<state, batch>>

Cancels == Init /\ [][EndsNext \/ Cancelling]_<<state, batch>>

Requested == state.cancelRequested /\ UNCHANGED <<state, batch>>

Requests == Init /\ [][EndsNext \/ Requested]_<<state, batch>>

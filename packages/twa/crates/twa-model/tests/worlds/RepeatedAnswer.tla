---- MODULE WorkflowRuntime ----
EXTENDS Values

Initial == [status |-> "new", messages |-> 0, cancelRequested |-> FALSE, lost |-> 0, live |-> {}, choices |-> <<>>, assumed |-> ""]

Guessing(s) == s

Recorded(s) == s

Holds(events, kinds) == \E i \in DOMAIN events : events[i].event \in kinds

Batches(s) == {<<[event |-> "reply", id |-> 1]>>}

Suppositions(s, events) == <<>>

Runs(s, events) == <<[s EXCEPT !.status = "running", !.live = {1}]>>

Losable(s) == {}

Permissions(s, id) == {}

Lose(s, id, permits) == s

Lost(s, id, permits) == <<>>

====

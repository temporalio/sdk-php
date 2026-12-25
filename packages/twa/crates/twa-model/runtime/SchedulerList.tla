---- MODULE SchedulerList ----
EXTENDS WorkflowRuntime

NoWait == [next |-> "", catch |-> "", into |-> ""]

ActiveScopes(s) ==
    IF Closed(s) THEN {}
    ELSE (IF s.scopes = <<>> THEN {} ELSE {1}) \cup RunningHandlers(s)

FirstObjects(s) == IF Closed(s) \/ s.heap = <<>> THEN {} ELSE {1} \cup DOMAIN Heap

ScopesOf(s, p) ==
    IF "cancellers" \notin DOMAIN s THEN {}
    ELSE {c \in DOMAIN s.scopes : s.scopes[c].kind \in {"scope", "callback"} /\ s.scopes[c].promise = p}

IsSpent(s, hook) ==
    /\ hook.on = "await"
    /\ \A i \in DOMAIN s.awaits : s.awaits[i].promise /= hook.id
    /\ \A i \in DOMAIN s.promises[hook.id].then :
        LET callback == s.promises[hook.id].then[i] IN
        \/ callback.on = "cleanup"
        \/ callback.on = "loop" /\ \A j \in DOMAIN s.promises[callback.promise].then :
               LET next == s.promises[callback.promise].then[j] IN next.on = "collect" /\ s.promises[next.promise].status /= "pending"

WithoutRepeats(s, hooks) ==
    LET kept == SelectSeq([i \in DOMAIN hooks |-> i], LAMBDA i : i = 1 \/ ~IsSpent(s, hooks[i]) \/ ~IsSpent(s, hooks[i - 1]))
    IN [i \in DOMAIN kept |-> hooks[kept[i]]]

SettledScope(s, scope) ==
    [scope EXCEPT !.onCancel = IF Len(@) < 2 THEN @ ELSE WithoutRepeats(s, @), !.pc = IF scope.closed \/ scope.wait.next /= "" THEN "" ELSE @]

IsLate(s, callback) ==
    /\ callback.on \in {"some", "collect", "race", "forward", "keep", "unknown", "nexus"}
    /\ s.promises[callback.promise].status /= "pending"

WithoutLate(s, callbacks) ==
    LET late == {i \in DOMAIN callbacks : IsLate(s, callbacks[i])}
        IsFirst(i) == \A j \in late : i <= j
        kept == SelectSeq([i \in DOMAIN callbacks |-> i], LAMBDA i : i \notin late \/ IsFirst(i))
    IN IF Cardinality(late) < 2 THEN callbacks ELSE [i \in DOMAIN kept |-> callbacks[kept[i]]]

SettledPromise(s, promise) ==
    IF promise.status = "pending" THEN IF "cancellers" \in DOMAIN s THEN promise ELSE [promise EXCEPT !.then = WithoutLate(s, @)]
    ELSE [promise EXCEPT !.left = 0, !.slots = <<>>]

EndedScope(scope) ==
    [scope EXCEPT !.pc = "", !.wait = NoWait, !.error = Null, !.cancelReason = Null, !.vars = <<>>, !.up = 0, !.onCancel = <<>>]

EndedPromise(promise) == [promise EXCEPT !.value = Null, !.then = <<>>, !.slots = <<>>, !.left = 0, !.scope = 0]

EndedAwaits(s) ==
    LET dropped == SelectSeq(s.awaits, LAMBDA await : ~IsYielded(s, await.promise)) IN
    [i \in DOMAIN dropped |-> [dropped[i] EXCEPT !.closure = Null]]

Ended(s) ==
    [s EXCEPT !.scopes = [c \in DOMAIN @ |-> EndedScope(@[c])], !.promises = [p \in DOMAIN @ |-> EndedPromise(@[p])],
              !.awaits = EndedAwaits(s), !.requests = <<>>, !.loop = Initial.loop, !.versions = <<>>]

WithoutCancellers(s) == IF "cancellers" \in DOMAIN s THEN [s EXCEPT !.cancellers = <<>>] ELSE s

WithoutHandlers(s) == IF "registry" \in DOMAIN s THEN [s EXCEPT !.registry = Registering(<<>>, <<>>).registry] ELSE s

SchedulerSettled(s) ==
    IF Closed(s) THEN WithoutHandlers(WithoutCancellers(Ended(s)))
    ELSE [s EXCEPT !.scopes = [c \in DOMAIN @ |-> SettledScope(s, @[c])], !.promises = [p \in DOMAIN @ |-> SettledPromise(s, @[p])]]

====

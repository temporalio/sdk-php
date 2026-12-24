---- MODULE WorkflowRuntime ----
EXTENDS PhpValues

CONSTANTS Program(_, _), Condition(_, _), Handler(_, _), Validator(_), Results(_), Errors(_, _), LostErrors(_, _), Heap, PhpErrors,
          Tuples, Signals, Updates, MaxMessages, BatchSize, Cancellable, DeferredHandlerStart, PropagateCancellation, LostAttempts, MinimumVersions, Details, Cut(_)

Canceled(message) == Throwable("CanceledFailure", message, Null)

Items(n) == ToString(n) \o (IF n = 1 THEN " item" ELSE " items")

Wrapped(class, previous) == Throwable(class, "", previous)

NexusFailure(message, previous) == Throwable("NexusOperationFailure", message, previous)

Unsuccessful(previous) == NexusFailure("nexus operation completed unsuccessfully", previous)

Scope(parent, detached, layer, kind, promise, closure) ==
    [parent |-> parent, detached |-> detached, layer |-> layer, kind |-> kind, promise |-> promise,
     cancelled |-> FALSE, cancelReason |-> Null, closed |-> FALSE, continued |-> FALSE, onCancel |-> <<>>, update |-> "",
     pc |-> closure.pc, vars |-> closure.vars, up |-> closure.up, error |-> Null,
     wait |-> [next |-> "", catch |-> "", into |-> ""]]

Initial ==
    [heap |-> Heap, time |-> 0, current |-> 0, scopes |-> <<>>, promises |-> <<>>, loop |-> [signal |-> <<>>, tick |-> <<>>],
     out |-> <<>>, requests |-> <<>>, nextId |-> 0, awaits |-> <<>>, groups |-> 0,
     versions |-> <<>>, replay |-> FALSE, effects |-> <<>>, unsupportedVersion |-> <<>>,
     operations |-> <<>>, live |-> {}, pipeline |-> <<>>, replies |-> <<>>, commands |-> <<>>,
     status |-> "new", result |-> Null, messages |-> 0, cancelRequested |-> FALSE, lost |-> 0, phpError |-> Null, old |-> FALSE, assumed |-> ""]

Ghost(patterns, logged) ==
    LET fields == DOMAIN Initial \cup (IF DOMAIN patterns = {} THEN {} ELSE {"received"}) \cup (IF logged THEN {"updates"} ELSE {})
    IN [field \in fields |-> CASE field = "received" -> [label \in DOMAIN patterns |-> [pattern |-> patterns[label], count |-> 0]]
                               [] field = "updates" -> <<>>
                               [] OTHER -> Initial[field]]

Guessing(s) == [tape |-> <<>>, asked |-> FALSE, guessed |-> FALSE, choices |-> <<>>, answers |-> <<>>, remembered |-> <<>>, cut |-> {}] @@ s

NoHandlers == [handlers |-> <<>>, validators |-> <<>>]

Registering(s, updates) ==
    [registry |-> [signals |-> <<>>, updates |-> <<>>, queries |-> <<>>, order |-> updates, dynamicSignal |-> NoHandlers, dynamicUpdate |-> NoHandlers,
                   dynamicQuery |-> <<>>, waiting |-> <<>>]] @@ s

Abandoning(s, handlers) == [abandoned |-> [handlers |-> handlers, scopes |-> {}]] @@ s

IsAsked(s) == "asked" \in DOMAIN s /\ (s.asked \/ s.cut /= {})

Guess(s, place) ==
    IF s.tape = <<>> THEN [state |-> [s EXCEPT !.asked = TRUE], answer |-> FALSE]
    ELSE [state |-> [s EXCEPT !.tape = Tail(@), !.guessed = TRUE, !.choices = Append(@, [event |-> "choice", answer |-> Head(s.tape)] @@ place)],
          answer |-> Head(s.tape)]

GuessesOf(s, run) ==
    IF "tape" \notin DOMAIN s THEN s
    ELSE [s EXCEPT !.tape = run.tape, !.asked = run.asked, !.guessed = run.guessed, !.choices = run.choices, !.remembered = run.remembered, !.cut = run.cut]

Remember(s, key, answer) == [s EXCEPT !.remembered = (key :> answer) @@ @]

Fits(values, pattern) == Len(values) = pattern.size /\ \A i \in DOMAIN pattern.fixed : Same(values[i], pattern.fixed[i])

Matches(message, pattern) == pattern.name \in DOMAIN message /\ (pattern.size < 0 \/ Fits(message[pattern.name], pattern))

Done(state, value) == [state |-> state, ok |-> TRUE, value |-> value]
Thrown(state, value) == [state |-> state, ok |-> FALSE, value |-> value]

Remove(sequence, item) == SelectSeq(sequence, LAMBDA other : other /= item)

Omit(function, key) == [k \in DOMAIN function \ {key} |-> function[k]]

Restore(s, after) == [after EXCEPT !.current = s.current]

NewPromise(s) == [s EXCEPT !.promises = Append(@, [status |-> "pending", value |-> Null, then |-> <<>>, slots |-> <<>>, left |-> 0, scope |-> 0])]

LastPromise(s) == Len(s.promises)

RECURSIVE Failure(_)
Failure(error) ==
    IF error \in {Null, Opaque} THEN error
    ELSE Throwable(IF "sent" \in DOMAIN error THEN error.sent ELSE error.class, error.message, Failure(error.previous))

Send(s, command) ==
    LET sent == IF "failure" \in DOMAIN command THEN [command EXCEPT !.failure = Failure(@)] ELSE command IN
    [s EXCEPT !.out = Append(@, sent)]

RECURSIVE Step(_, _), Settle(_, _, _, _), Fire(_, _, _, _), Notify(_, _, _, _), Subscribe(_, _, _)
RECURSIVE Start(_, _), Tick(_), Emit(_, _), Resume(_, _, _, _), CheckConditions(_, _), CancelScope(_, _, _)
RECURSIVE CancelEach(_, _, _, _), Finish(_, _, _, _), Raise(_, _, _, _), Close(_, _, _, _, _), Perform(_, _, _)
RECURSIVE SubscribeEach(_, _, _, _), RunCallback(_, _, _, _, _), CancelPromise(_, _)

RECURSIVE NoticedEach(_, _)
NoticedEach(s, choices) == IF choices = <<>> THEN s ELSE NoticedEach(Noticed(s, Head(choices)), Tail(choices))

Written(s) == <<s.heap, [scope \in DOMAIN s.scopes |-> s.scopes[scope].vars]>>

RECURSIVE Decide(_, _, _)
Decide(s, closure, promise) ==
    IF "guesses" \notin DOMAIN closure THEN [state |-> s, value |-> Condition(s, closure)]
    ELSE LET guesses == closure.guesses
             KeyOf(i) == <<IF guesses[i].shared THEN 0 ELSE promise, guesses[i].name>>
             Given(i) == IF KeyOf(i) \in DOMAIN s.remembered THEN {s.remembered[KeyOf(i)]}
                         ELSE IF KeyOf(i) \in DOMAIN s.answers /\ Same(s.answers[KeyOf(i)].written, Written(s)) THEN {s.answers[KeyOf(i)].answer}
                         ELSE BOOLEAN
             decided == Condition(s, [given |-> [i \in DOMAIN guesses |-> Given(i)]] @@ closure)
         IN IF decided.asks = 0 THEN [state |-> s, value |-> decided.value]
            ELSE LET asked == guesses[decided.asks]
                     key == KeyOf(decided.asks)
                     guess == Guess(s, asked.place)
                 IN Decide(IF asked.lasts THEN Remember(guess.state, key, guess.answer)
                           ELSE [guess.state EXCEPT !.answers = (key :> [answer |-> guess.answer, written |-> Written(s)]) @@ @], closure, promise)

Evaluated(s, closure, promise) ==
    LET noticed == IF "reads" \in DOMAIN closure THEN NoticedEach(s, Condition(s, [closure EXCEPT !.pc = closure.reads])) ELSE s
        decided == Decide(noticed, closure, promise) IN
    IF "forgets" \in DOMAIN closure THEN [decided EXCEPT !.state = Forget(@, closure.forgets)] ELSE decided

ResolveConditions(s) == CheckConditions(s, s.awaits)

CheckConditions(s, awaits) ==
    IF awaits = <<>> THEN s
    ELSE LET await == Head(awaits)
             checked == Evaluated(s, await.closure, await.promise)
         IN CheckConditions(
             IF KnownTruth(checked.value)
             THEN LET settled == Settle([checked.state EXCEPT !.awaits = Remove(@, await)], await.promise, TRUE, Null) IN
                  [settled EXCEPT !.awaits = SelectSeq(@, LAMBDA other : other.group /= await.group)]
             ELSE checked.state,
             Tail(awaits))

Settle(s, p, ok, value) ==
    IF s.promises[p].status /= "pending" THEN s
    ELSE Fire([s EXCEPT !.promises[p] = [@ EXCEPT !.status = IF ok THEN "fulfilled" ELSE "rejected", !.value = value, !.then = <<>>]],
              s.promises[p].then, ok, value)

Fire(s, callbacks, ok, value) ==
    IF callbacks = <<>> THEN s
    ELSE Fire(Notify(s, Head(callbacks), ok, value), Tail(callbacks), ok, value)

Subscribe(s, p, callback) ==
    IF s.promises[p].status = "pending"
    THEN [s EXCEPT !.promises[p].then = Append(@, callback)]
    ELSE Notify(s, callback, s.promises[p].status = "fulfilled", s.promises[p].value)

Cancelling(s, p, targets, parent) ==
    IF "cancellers" \in DOMAIN s THEN [s EXCEPT !.cancellers = (p :> [targets |-> targets, parent |-> parent, cancelled |-> 0]) @@ @] ELSE s

ParentCanceller(s, p, parent) ==
    IF "cancellers" \in DOMAIN s /\ parent \in DOMAIN s.cancellers /\ s.promises[parent].status = "pending" THEN Cancelling(s, p, <<>>, parent) ELSE s

RECURSIVE CancelTargets(_, _)
CancelTargets(s, targets) == IF targets = <<>> THEN s ELSE CancelTargets(CancelPromise(s, Head(targets)), Tail(targets))

SubscribeEach(s, promises, callback, i) ==
    IF i > Len(promises) THEN s
    ELSE SubscribeEach(Subscribe(s, promises[i], [callback EXCEPT !.slot = i]), promises, callback, i + 1)

Completable(s, c, inner, wraps) ==
    LET created == NewPromise(s)
        p == LastPromise(created)
        callback == [on |-> "loop", promise |-> p, layer |-> s.scopes[c].layer, scope |-> c]
    IN Done(Subscribe([created EXCEPT !.promises[p].scope = IF wraps THEN c ELSE 0], inner, callback), p)

RejectedRequest == "Attempt to send request to cancelled scope"

RECURSIVE IsCancellation(_)
IsCancellation(error) == error \notin {Null, Opaque} /\ (error.class = "CanceledFailure" \/ IsCancellation(error.previous))

HandlesCancellation(s) == \E i \in DOMAIN s.scopes : IsCancellation(s.scopes[i].error)

CancelledRequest(s, c) ==
    LET numbered == [s EXCEPT !.nextId = @ + 1] IN
    Thrown(IF "rejected" \in DOMAIN s /\ HandlesCancellation(s) THEN [numbered EXCEPT !.rejected = s.scopes[c].pc] ELSE numbered,
           Canceled(RejectedRequest))

Request(s, c, command, cancellable) ==
    LET local == s.replay /\ command.command = "SideEffect"
        id == IF local THEN 0 - Len(s.promises) - 1 ELSE s.nextId + 1
        numbered == IF local THEN s ELSE [s EXCEPT !.nextId = id]
    IN IF cancellable /\ s.scopes[c].cancelled
       THEN CancelledRequest(s, c)
       ELSE LET queued == NewPromise(Send(numbered, [id |-> id] @@ command))
                inner == LastPromise(queued)
                hook == [on |-> IF command.command = "ExecuteNexusOperation" /\ ~cancellable THEN "abandon" ELSE "request", id |-> id, cancellable |-> cancellable]
                hooked == [queued EXCEPT !.requests = (id :> inner) @@ @, !.scopes[c].onCancel = Append(@, hook)]
            IN Completable(Subscribe(hooked, inner, [on |-> "cleanup", scope |-> c, hook |-> hook]), c, inner,
                           command.command \in {"NewTimer", "SignalExternalWorkflow", "CancelExternalWorkflow"})

Defer(s, c, ok, value) ==
    LET queued == [s EXCEPT !.loop[s.scopes[c].layer] = Append(@, [do |-> "resume", target |-> c, ok |-> ok, value |-> value])]
    IN IF queued.out = <<>> THEN Tick(queued) ELSE queued

Tick(s) == Emit(Emit(s, "signal"), "tick")

Emit(s, layer) ==
    IF s.loop[layer] = <<>> THEN s
    ELSE LET entry == Head(s.loop[layer])
             popped == [s EXCEPT !.loop[layer] = Tail(@)]
         IN Emit(CASE entry.do = "start" -> Restore(s, Start(popped, 1))
                   [] entry.do = "resume" -> Restore(s, Resume(popped, entry.target, entry.ok, entry.value))
                   [] entry.do = "settle" -> Restore(s, Settle([popped EXCEPT !.current = entry.scope], entry.target, entry.ok, entry.value)), layer)

IsError(value) == value.class \in PhpErrors

Panic(s, c, error) == Request([s EXCEPT !.phpError = IF @ = Null THEN error ELSE @], c, [command |-> "Panic", failure |-> error], FALSE).state

Misused(s, message) ==
    LET error == Throwable("BadMethodCallException", message, Null) IN Thrown([s EXCEPT !.phpError = IF @ = Null THEN error ELSE @], error)

Complete(s, ok, value) ==
    IF ~ok /\ IsError(value) THEN Panic(s, 1, value)
    ELSE IF ok /\ s.scopes[1].continued THEN s
    ELSE Request(s, 1, IF ok THEN [command |-> "CompleteWorkflow", result |-> value] ELSE [command |-> "CompleteWorkflow", failure |-> value], FALSE).state

CancelTimer(s, c, timer) ==
    IF s.promises[s.requests[timer]].status = "pending"
    THEN Request(s, c, [command |-> "Cancel", ids |-> <<timer>>], TRUE)
    ELSE Done(s, 0)

TimedOut(s, callback, ok, value) ==
    IF ~ok THEN Settle(s, callback.promise, FALSE, value)
    ELSE IF callback.timer \notin DOMAIN s.requests THEN Settle(s, callback.promise, TRUE, FALSE)
    ELSE LET cancel == CancelTimer(s, callback.scope, callback.timer) IN
         IF cancel.ok THEN Settle(cancel.state, callback.promise, TRUE, TRUE)
         ELSE Settle(cancel.state, callback.promise, FALSE, cancel.value)

Collect(s, callback, ok, value) ==
    LET p == callback.promise
        promise == s.promises[p]
        filled == [s EXCEPT !.promises[p].slots[callback.slot] = value, !.promises[p].left = @ - 1,
                            !.promises[p].value = IF ok \/ promise.left < Len(promise.slots) THEN @ ELSE value]
    IN IF promise.status /= "pending" THEN s
       ELSE IF ok = callback.first THEN Settle(s, p, ok, value)
       ELSE IF promise.left > 1 THEN filled
       ELSE IF ok THEN Settle(filled, p, TRUE, [i \in 1..Len(callback.keys) |-> Entry(callback.keys[i], filled.promises[p].slots[i])])
       ELSE Settle(filled, p, FALSE, filled.promises[p].value)

Linked(s, callback) ==
    IF callback.links = <<>> THEN s ELSE [s EXCEPT !.promises[callback.promise].slots = <<callback.links[callback.slot]>>]

CollectSome(s, callback, ok, value) ==
    LET p == callback.promise
        promise == s.promises[p]
    IN IF promise.status /= "pending" THEN s
       ELSE IF ~ok THEN
           IF promise.left + 1 = callback.limit
           THEN Settle(s, p, FALSE, [count |-> callback.limit] @@ Wrapped("Reasons", Null))
           ELSE [s EXCEPT !.promises[p].left = @ + 1]
       ELSE IF callback.keys = <<>> THEN Settle(Linked(s, callback), p, TRUE, value)
       ELSE LET values == Append(promise.slots, Entry(callback.keys[callback.slot], value)) IN
            IF Len(values) = callback.count THEN Settle(s, p, TRUE, values)
            ELSE [s EXCEPT !.promises[p].slots = values]

NexusResult(s, callback, value) ==
    IF callback.result = 0 THEN value ELSE [token |-> IF value.async THEN value.token ELSE Null, promise |-> callback.result]

NexusError(s, callback, error) ==
    LET start == s.promises[callback.start]
        token == IF start.status = "fulfilled" /\ start.value.async THEN start.value.token ELSE ""
        failure == IF error.class = "NexusOperationFailure" THEN error
                   ELSE IF error.class = "CanceledFailure" THEN NexusFailure("nexus operation cancelled", error)
                   ELSE Unsuccessful(error)
    IN callback.names @@ [operationToken |-> token] @@ failure

Reduce(s, callback) ==
    IF callback.index = Len(callback.promises) THEN Settle(s, callback.promise, TRUE, callback.carry)
    ELSE LET next == callback.promises[callback.index + 1] IN Subscribe(s, next, [callback EXCEPT !.on = "reduced", !.scope = s.promises[next].scope])

Reduced(s, callback, value) ==
    LET given == <<callback.carry, value, callback.index, Len(callback.promises)>>
        Given(name) == given[CHOOSE i \in DOMAIN callback.names : callback.names[i] = name]
        vars == [name \in DOMAIN callback.reducer.vars |-> IF \E i \in DOMAIN callback.names : callback.names[i] = name THEN Given(name) ELSE callback.reducer.vars[name]]
        created == NewPromise(s)
        p == LastPromise(created)
        ran == RunCallback(created, [promise |-> p, scope |-> callback.scope, keeps |-> FALSE], [callback.reducer EXCEPT !.vars = vars], TRUE, value)
    IN Subscribe(ran, p, [callback EXCEPT !.on = "reduce", !.index = @ + 1])

Notify(s, callback, ok, value) ==
    CASE callback.on = "resume" -> Defer(s, callback.scope, ok, value)
      [] callback.on = "cleanup" -> LET resolved == ResolveConditions([s EXCEPT !.current = callback.scope]) IN
                                    [resolved EXCEPT !.current = s.current, !.scopes[callback.scope].onCancel = Remove(@, callback.hook)]
      [] callback.on = "loop" -> [s EXCEPT !.loop[callback.layer] = Append(@, [do |-> "settle", target |-> callback.promise, scope |-> callback.scope, ok |-> ok, value |-> value])]
      [] callback.on = "then" -> LET handler == IF ok THEN callback.success ELSE callback.failure IN
                                  IF handler = Null \/ (~ok /\ "classes" \in DOMAIN callback /\ value.class \notin callback.classes) THEN Settle(s, callback.promise, ok, value)
                                  ELSE IF "into" \in DOMAIN handler THEN RunCallback(s, callback, handler, ok, value)
                                  ELSE LET evaluated == Evaluated(s, [argument |-> value] @@ handler, callback.promise)
                                       IN Settle(evaluated.state, callback.promise, TRUE, evaluated.value)
      [] callback.on = "forward" -> Settle(s, callback.promise, ok, value)
      [] callback.on = "keep" -> Settle(s, callback.promise, ok /\ callback.ok, IF ok THEN callback.value ELSE value)
      [] callback.on = "race" -> IF s.promises[callback.promise].status /= "pending" THEN s ELSE Settle(Linked(s, callback), callback.promise, ok, value)
      [] callback.on = "started" -> IF ok THEN Subscribe(s, callback.result, [on |-> "forward", promise |-> callback.promise])
                                    ELSE Settle(s, callback.promise, FALSE, value)
      [] callback.on = "unknown" -> Settle(s, callback.promise, ok, IF ok THEN Opaque ELSE value)
      [] callback.on = "nexus" -> Settle(s, callback.promise, ok, IF ok THEN NexusResult(s, callback, value) ELSE NexusError(s, callback, value))
      [] callback.on = "signal" -> IF ~ok THEN Settle(s, callback.promise, FALSE, value)
                                   ELSE LET request == Request(s, callback.scope, [child |-> s.heap[callback.stub].id] @@ callback.request, TRUE) IN
                                        IF request.ok
                                        THEN Subscribe(request.state, request.value, [on |-> "unknown", promise |-> callback.promise])
                                        ELSE Settle(request.state, callback.promise, FALSE, request.value)
      [] callback.on = "some" -> CollectSome(s, callback, ok, value)
      [] callback.on = "reduce" -> IF ok THEN Reduce(s, [callback EXCEPT !.carry = value]) ELSE Settle(s, callback.promise, FALSE, value)
      [] callback.on = "reduced" -> IF ok THEN Reduced(s, callback, value) ELSE Settle(s, callback.promise, FALSE, value)
      [] callback.on = "collect" -> Collect(s, callback, ok, value)
      [] callback.on = "group" -> Settle([s EXCEPT !.awaits = SelectSeq(@, LAMBDA other : other.group /= callback.group)], callback.promise, ok, value)
      [] callback.on = "timeout" -> TimedOut(s, callback, ok, value)
      [] callback.on = "complete" -> Complete(s, ok, value)
      [] callback.on = "updated" -> IF ~ok /\ IsError(value) THEN Panic(s, callback.scope, value)
                                    ELSE Send(s, IF ok THEN [command |-> "UpdateCompleted", update |-> callback.update, result |-> value]
                                                 ELSE [command |-> "UpdateCompleted", update |-> callback.update, failure |-> value])

RunCallback(s, callback, handler, ok, value) ==
    LET c == Len(s.scopes) + 1
        entered == IF callback.scope = 0 THEN s ELSE [s EXCEPT !.current = callback.scope]
        inner == NewPromise(entered)
        p == IF callback.keeps THEN LastPromise(inner) ELSE callback.promise
        kept == IF callback.keeps THEN Subscribe(inner, p, [on |-> "keep", promise |-> callback.promise, ok |-> ok, value |-> value]) ELSE entered
        closure == IF handler.into = "" THEN handler ELSE [handler EXCEPT !.vars[handler.into] = value]
    IN Restore(s, Step([kept EXCEPT !.scopes = Append(@, Scope(0, TRUE, "tick", "callback", p, closure))], c))

RunHandler(s, c, handler, reason) ==
    LET created == NewPromise(s)
        p == LastPromise(created)
        ran == RunCallback(created, [promise |-> p, scope |-> c, keeps |-> FALSE], handler, TRUE, reason)
    IN IF Assert(ran.promises[p].status /= "rejected", "A callback of onCancel() throws an exception. The model does not know which code gets this exception.")
       THEN ran ELSE ran

Follows(s, p) == \E c \in 1..Len(s.scopes) : s.scopes[c].kind = "callback" /\ s.scopes[c].promise = p /\ s.scopes[c].closed

CancelPromise(s, p) ==
    LET scopes == {c \in 1..Len(s.scopes) : s.scopes[c].kind = "scope" /\ s.scopes[c].promise = p}
        canceller == s.cancellers[p]
        taken == [s EXCEPT !.cancellers = Omit(@, p)]
        parent == canceller.parent
        counted == [taken EXCEPT !.cancellers[parent].cancelled = @ + 1]
    IN IF scopes /= {} THEN CancelScope(s, CHOOSE c \in scopes : TRUE, Null)
       ELSE IF s.promises[p].status /= "pending" THEN s
       ELSE IF ~Assert(~Follows(s, p), "The model does not cancel a promise that waits for the promise of its callback.") THEN s
       ELSE IF p \notin DOMAIN s.cancellers THEN s
       ELSE IF parent = 0 THEN CancelTargets(taken, canceller.targets)
       ELSE IF parent \notin DOMAIN taken.cancellers THEN taken
       ELSE IF counted.cancellers[parent].cancelled < Len(s.promises[parent].then) THEN counted
       ELSE CancelPromise(counted, parent)

CancelEach(s, c, hooks, reason) ==
    IF hooks = <<>> THEN s
    ELSE LET hook == Head(hooks)
             unhooked == [s EXCEPT !.scopes[c].onCancel = Remove(@, hook)]
             queued == {i \in 1..Len(s.out) : "id" \in DOMAIN s.out[i] /\ s.out[i].id = hook.id}
         IN CancelEach(
                CASE hook.on = "scope" -> CancelScope(unhooked, hook.id, reason)
                  [] hook.on = "await" -> Settle(unhooked, hook.id, FALSE, IF reason = Null THEN Canceled("") ELSE reason)
                  [] hook.on = "handler" -> RunHandler(unhooked, c, hook.handler, reason)
                  [] hook.on \in {"request", "abandon"} ->
                         IF queued /= {}
                         THEN Settle([unhooked EXCEPT !.out = SelectSeq(@, LAMBDA command : "id" \notin DOMAIN command \/ command.id /= hook.id),
                                                      !.requests = Omit(@, hook.id)],
                                     s.requests[hook.id], FALSE, Canceled("internal cancel"))
                         ELSE IF ~hook.cancellable /\ hook.on = "request" THEN unhooked
                         ELSE LET id == s.nextId + 1
                                  sent == NewPromise(Send([unhooked EXCEPT !.nextId = id], [id |-> id, command |-> "Cancel", ids |-> <<hook.id>>]))
                                  tracked == [sent EXCEPT !.requests = (id :> LastPromise(sent)) @@ @]
                              IN IF hook.on = "request" THEN tracked
                                 ELSE Settle([tracked EXCEPT !.requests = Omit(@, hook.id)], s.requests[hook.id], FALSE, Canceled("nexus operation cancelled")),
                c, Tail(hooks), reason)

CancelScope(s, c, reason) ==
    IF s.scopes[c].detached \/ s.scopes[c].cancelled THEN s
    ELSE Restore(s, CancelEach([s EXCEPT !.current = c, !.scopes[c].cancelled = TRUE, !.scopes[c].cancelReason = reason], c, s.scopes[c].onCancel, reason))

OnCancel(s, c, hook) ==
    IF PropagateCancellation /\ s.scopes[c].cancelled
    THEN CancelEach(s, c, <<hook>>, s.scopes[c].cancelReason)
    ELSE [s EXCEPT !.scopes[c].onCancel = Append(@, hook)]

NewScope(s, parent, detached, layer, kind, closure) ==
    LET prepared == NewPromise(s)
        child == Len(s.scopes) + 1
        opened == [prepared EXCEPT !.scopes = Append(@, Scope(parent, detached, layer, kind, LastPromise(prepared), closure))]
    IN IF parent = 0 THEN opened
       ELSE OnCancel(opened, parent, [on |-> "scope", id |-> child, cancellable |-> TRUE])

Start(s, c) == Step(ResolveConditions([s EXCEPT !.current = c]), c)

Close(s, c, ok, value, follow) ==
    IF s.scopes[c].closed THEN s
    ELSE LET closed == [s EXCEPT !.scopes[c].closed = TRUE]
             p == s.scopes[c].promise
             result == IF follow THEN Subscribe(closed, value, [on |-> "forward", promise |-> p]) ELSE Settle(closed, p, ok, value)
             settled == IF s.scopes[c].kind = "callback" THEN result ELSE ResolveConditions([result EXCEPT !.current = c])
             parent == s.scopes[c].parent
             unhooked == IF parent = 0 THEN settled
                         ELSE [settled EXCEPT !.scopes[parent].onCancel = Remove(@, [on |-> "scope", id |-> c, cancellable |-> TRUE])]
         IN IF ~ok /\ s.scopes[c].kind = "signal" THEN Complete(unhooked, FALSE, value) ELSE unhooked

Finish(s, c, value, follow) == Close(s, c, TRUE, value, follow)

Raise(s, c, catch, error) ==
    IF catch = "" THEN Close(s, c, FALSE, error, FALSE)
    ELSE Step([s EXCEPT !.scopes[c].pc = catch, !.scopes[c].error = error], c)

Bind(s, c, next, into, value) ==
    [s EXCEPT !.scopes[c].pc = next, !.scopes[c].vars = IF into = "" THEN @ ELSE [@ EXCEPT ![into] = value]]

Resume(s, c, ok, value) ==
    LET wait == s.scopes[c].wait
        resumed == [s EXCEPT !.current = c]
    IN IF s.scopes[c].closed THEN s
       ELSE IF ok THEN Step(Bind(resumed, c, wait.next, wait.into, value), c)
       ELSE Raise(resumed, c, wait.catch, value)

WaitScope(s, c, target) ==
    LET scope == s.scopes[target] IN
    IF scope.cancelled THEN Resume(s, c, FALSE, IF PropagateCancellation /\ scope.cancelReason /= Null THEN scope.cancelReason ELSE Canceled(""))
    ELSE Subscribe(s, scope.promise, [on |-> "resume", scope |-> c])

Suspend(s, c, block) ==
    LET active == IF s.scopes[c].wait.next = "" THEN s ELSE [s EXCEPT !.current = c]
        waiting == ResolveConditions(ResolveConditions([active EXCEPT !.scopes[c].wait = [next |-> block.next, catch |-> block.catch, into |-> block.into]]))
        target == block.value
        resume == [on |-> "resume", scope |-> c]
    IN CASE block.kind = "promise" -> Subscribe(waiting, target, resume)
         [] block.kind = "scope" -> WaitScope(waiting, c, target)
         [] block.kind = "generator" -> LET child == Len(waiting.scopes) + 1
                                        IN WaitScope(Start(NewScope(waiting, c, FALSE, "tick", "scope", target), child), c, child)
         [] block.kind = "value" -> Step(Bind([waiting EXCEPT !.scopes[c].wait.next = ""], c, block.next, block.into, target), c)

Upserted(s, operation) ==
    LET updates == operation.updates
        IsUpdated(entry) == \E i \in DOMAIN updates : updates[i].name = entry.name
    IN [s EXCEPT ![operation.field] = IF updates = Opaque THEN <<>> ELSE SelectSeq(@, LAMBDA entry : ~IsUpdated(entry)) \o updates]

Handled(call, value) ==
    CASE call \in {"new", "clone", "childStub", "cancel", "cancelPromise", "onCancel", "resolve", "register"} -> value
      [] call = "async" -> [scope |-> value]
      [] call = "deferred" -> [deferred |-> value]
      [] OTHER -> [promise |-> value]

Step(s, c) ==
    IF IsAsked(s) THEN s
    ELSE LET block == Program(s, c) IN
    CASE block.do = "jump" -> Step([block.state EXCEPT !.scopes[c].pc = block.next], c)
      [] block.do = "main" -> LET ready == [block.state EXCEPT !.scopes[c].pc = block.next]
                              IN IF DeferredHandlerStart THEN [ready EXCEPT !.loop.tick = Append(@, [do |-> "start"])]
                                 ELSE Start(ready, c)
      [] block.do = "call" -> LET call == Perform(block.state, block.state.current, block.operation) IN
                              IF call.ok THEN Step(Bind(call.state, c, block.next, block.into, Handled(block.operation.call, call.value)), c)
                              ELSE Raise(call.state, c, block.catch, call.value)
      [] block.do = "choose" -> IF block.known THEN Step(Bind(block.state, c, block.next, block.into, block.answer), c)
                                ELSE LET guess == Guess(block.state, block.place)
                                         kept == IF "key" \in DOMAIN block THEN Remember(guess.state, block.key, guess.answer) ELSE guess.state
                                     IN Step(Bind(kept, c, block.next, block.into, guess.answer), c)
      [] block.do = "cut" -> [block.state EXCEPT !.cut = @ \cup {block.loop}]
      [] block.do = "yield" -> Suspend(block.state, c, block)
      [] block.do = "return" -> Finish(block.state, c, block.value, block.follow)
      [] block.do = "throw" -> Raise(block.state, c, block.catch, block.value)

Combine(s, promises, keys, first) ==
    LET p == LastPromise(s) + 1
        created == NewPromise(s)
        sized == [Cancelling(created, p, promises, 0) EXCEPT !.promises[p].slots = [i \in 1..Len(promises) |-> Null], !.promises[p].left = Len(promises)]
    IN Done(SubscribeEach(sized, promises, [on |-> "collect", promise |-> p, slot |-> 0, first |-> first, keys |-> keys], 1), p)

RECURSIVE AwaitEach(_, _, _, _, _)
AwaitEach(s, c, group, closures, promises) ==
    IF closures = <<>> THEN [state |-> s, holds |-> FALSE, promises |-> promises]
    ELSE IF "promise" \in DOMAIN Head(closures) THEN AwaitEach(s, c, group, Tail(closures), Append(promises, Head(closures).promise))
    ELSE LET checked == Evaluated(s, [first |-> TRUE] @@ Head(closures), LastPromise(s) + 1) IN
    IF ToString(checked.value) = "TRUE"
    THEN [state |-> [checked.state EXCEPT !.awaits = SelectSeq(@, LAMBDA other : other.group /= group)], holds |-> TRUE, promises |-> promises]
    ELSE LET created == NewPromise(checked.state)
             inner == LastPromise(created)
             hook == [on |-> "await", id |-> inner, cancellable |-> TRUE]
             hooked == OnCancel([created EXCEPT !.awaits = Append(@, [group |-> group, closure |-> Head(closures), promise |-> inner])], c, hook)
             outer == Completable(Subscribe(hooked, inner, [on |-> "cleanup", scope |-> c, hook |-> hook]), c, inner, TRUE)
         IN AwaitEach(outer.state, c, group, Tail(closures), Append(promises, outer.value))

RECURSIVE IsYielded(_, _)
IsYielded(s, p) ==
    \/ s.promises[p].status /= "pending"
    \/ \E i \in DOMAIN s.promises[p].then :
        LET callback == s.promises[p].then[i] IN
        /\ callback.on /= "cleanup"
        /\ callback.on \in {"loop", "collect", "some", "race", "group", "timeout", "forward"} => IsYielded(s, callback.promise)

Settled(s, ok, value) == LET created == NewPromise(s) IN Done(Settle(created, LastPromise(created), ok, value), LastPromise(created))

Resolved(s, value) == Settled(s, TRUE, value)

Some(s, promises, links, keys, count) ==
    LET size == Len(promises) IN
    IF count < 1 THEN Resolved(s, <<>>)
    ELSE IF size < count THEN Settled(s, FALSE, Throwable("LengthException",
        "Input array must contain at least " \o Items(count) \o " but contains only " \o Items(size) \o ".", Null))
    ELSE LET created == NewPromise(s)
             p == LastPromise(created)
             callback == [on |-> "some", promise |-> p, slot |-> 0, links |-> links, keys |-> keys, count |-> count, limit |-> size - count + 1]
         IN Done(SubscribeEach(Cancelling(created, p, promises, 0), promises, callback, 1), p)

Await(s, c, closures, promises) ==
    LET group == s.groups + 1
        awaited == AwaitEach([s EXCEPT !.groups = group], c, group, closures, promises)
    IN IF awaited.holds THEN Resolved(awaited.state, TRUE)
       ELSE IF Len(awaited.promises) = 1 THEN Done(awaited.state, awaited.promises[1])
       ELSE LET any == Combine(awaited.state, awaited.promises, <<>>, TRUE)
                created == NewPromise(any.state)
            IN Done(Subscribe(ParentCanceller(created, LastPromise(created), any.value), any.value, [on |-> "group", group |-> group, promise |-> LastPromise(created)]), LastPromise(created))

NewTimer(operation) == [command |-> "NewTimer", seconds |-> operation.seconds, milliseconds |-> operation.milliseconds]


Fraction(part) ==
    CASE part = 0 -> ""
      [] part % 100 = 0 -> "." \o ToString(part \div 100)
      [] part % 10 = 0 -> "." \o (IF part \div 10 < 10 THEN "0" ELSE "") \o ToString(part \div 10)
      [] OTHER -> "." \o ZeroPadded(ToString(part), 3)

NegativeDuration(seconds, milliseconds) ==
    LET size == -seconds
        part == -milliseconds
        rest == ToString(size % 60) \o Fraction(part) \o "s"
        minutes == (size \div 60) % 60
        hours == size \div 3600
    IN "negative duration provided -" \o
       (IF size = 0 THEN ToString(part) \o "ms"
        ELSE IF hours > 0 THEN ToString(hours) \o "h" \o ToString(minutes) \o "m" \o rest
        ELSE IF minutes > 0 THEN ToString(minutes) \o "m" \o rest
        ELSE rest)

KnownDuration(command) == command.seconds /= Opaque /\ command.milliseconds /= Opaque

AwaitWithTimeout(s, c, operation) ==
    LET timer == Request(s, c, NewTimer(operation), TRUE) IN
    IF ~timer.ok THEN timer
    ELSE LET await == Await(timer.state, c, operation.closures, <<timer.value>>)
             created == NewPromise(await.state)
             p == LastPromise(created)
         IN Done(Subscribe(ParentCanceller(created, p, await.value), await.value, [on |-> "timeout", scope |-> c, timer |-> timer.state.nextId, promise |-> p]), p)

ComparesHistories(s) == "childSequence" \in DOMAIN s

Described(command, operation) == [field \in DOMAIN operation \cap {"limits", "place"} |-> operation[field]] @@ command

StartChild(s, c, operation) ==
    LET explicit == "workflowId" \in DOMAIN operation
        generate == ~explicit /\ ComparesHistories(s)
        next == IF generate THEN [s EXCEPT !.childSequence = @ + 1] ELSE s
        identity == IF explicit THEN [workflowId |-> operation.workflowId]
                    ELSE IF generate THEN [childNumber |-> next.childSequence] ELSE <<>>
        abandoned == IF "abandoned" \in DOMAIN operation THEN [abandoned |-> TRUE] ELSE <<>>
        child == Request(next, c, Described([command |-> "ExecuteChildWorkflow", name |-> operation.name, args |-> operation.args, wait |-> operation.wait] @@ identity @@ abandoned, operation), TRUE) IN
    IF operation.stub /= 0 /\ s.heap[operation.stub].id /= 0 /\ "again" \in DOMAIN operation THEN Misused(s, operation.again)
    ELSE IF operation.stub /= 0 /\ s.heap[operation.stub].id /= 0 THEN Thrown(s, Throwable("LogicException", "Child workflow already has been executed", Null))
    ELSE IF ~child.ok THEN child
    ELSE LET id == child.state.nextId
             started == Request(child.state, c, [command |-> "GetChildWorkflowExecution", child |-> id], TRUE)
             created == NewPromise(started.state)
             p == LastPromise(created)
             bound == IF operation.stub = 0 THEN created
                      ELSE Subscribe([created EXCEPT !.heap[operation.stub].id = id, !.heap[operation.stub].result = child.value], started.value,
                                     [on |-> "unknown", promise |-> s.heap[operation.stub].execution])
             reply == IF operation.result THEN [on |-> "started", result |-> child.value, promise |-> p] ELSE [on |-> "unknown", promise |-> p]
         IN Done(Subscribe(bound, started.value, reply), p)

StartNexus(s, c, operation) ==
    LET request == [command |-> "ExecuteNexusOperation", service |-> operation.service, name |-> operation.name, args |-> operation.args,
                    cancellation |-> operation.cancellation]
        sent == Request(s, c, Described(request, operation), operation.cancellation /= "Abandon")
        started == Request(sent.state, c, [command |-> "GetNexusOperationStarted", start |-> sent.state.nextId], TRUE)
    IN IF ~sent.ok THEN sent
       ELSE IF ~started.ok THEN started
       ELSE LET created == NewPromise(NewPromise(NewPromise(started.state)))
                result == LastPromise(created) - 2
                handle == result + 1
                called == handle + 1
                names == [endpoint |-> operation.endpoint, service |-> operation.service, operation |-> operation.name]
                callback == [on |-> "nexus", promise |-> result, result |-> 0, start |-> started.value, names |-> names]
                normalized == Subscribe(Subscribe(created, sent.value, callback), started.value, [callback EXCEPT !.promise = handle, !.result = result])
            IN IF operation.handle THEN Done(normalized, handle)
               ELSE Done(Subscribe(normalized, handle, [on |-> "started", result |-> result, promise |-> called]), called)

SignalChild(s, c, operation) ==
    LET created == NewPromise(s)
        p == LastPromise(created)
        stub == s.heap[operation.stub]
        request == Described([command |-> "SignalExternalWorkflow", name |-> operation.name, args |-> operation.args], operation)
    IN IF stub.id = 0 /\ operation.missing /= Null THEN Misused(s, operation.missing)
       ELSE Done(Subscribe(created, stub.execution, [on |-> "signal", scope |-> c, stub |-> operation.stub, request |-> request, promise |-> p]), p)

ReachExternal(s, c, command) ==
    LET sent == Request(s, c, command, TRUE)
        created == NewPromise(sent.state)
    IN IF ~sent.ok THEN sent ELSE Done(Subscribe(created, sent.value, [on |-> "unknown", promise |-> LastPromise(created)]), LastPromise(created))

ChildResult(s, stub) == IF stub.id = 0 THEN Thrown(s, Throwable("TypeError", Opaque, Null)) ELSE Done(s, stub.result)

Recorded(s) == Len(s.effects) > Len(SelectSeq(s.pipeline \o s.out, LAMBDA item : item.command = "SideEffect"))

NameOf(message) == CHOOSE name \in DOMAIN message : TRUE

IsKnown(entries, message) == \E i \in DOMAIN entries : Same(entries[i].message, message)

Known(entries, message) == entries[CHOOSE i \in DOMAIN entries : Same(entries[i].message, message)].closure

WithPolicy(s, message) ==
    LET c == Len(s.scopes) IN
    IF "abandoned" \in DOMAIN s /\ <<s.scopes[c].kind, NameOf(message)>> \in s.abandoned.handlers THEN [s EXCEPT !.abandoned.scopes = @ \cup {c}] ELSE s

StartSignal(s, message, closure) == Start(WithPolicy(NewScope(s, 1, TRUE, "signal", "signal", closure), message), Len(s.scopes) + 1)

RECURSIVE WithoutFirst(_, _)
WithoutFirst(messages, message) ==
    IF messages = <<>> THEN <<>>
    ELSE IF Same(Head(messages), message) THEN Tail(messages)
    ELSE <<Head(messages)>> \o WithoutFirst(Tail(messages), message)

RECURSIVE Release(_, _, _)
Release(s, messages, entries) ==
    IF messages = <<>> THEN s
    ELSE LET message == Head(messages)
             is_dynamic == entries = <<>>
             taken == [s EXCEPT !.registry.waiting = WithoutFirst(@, message)]
         IN Release(IF is_dynamic /\ NameOf(message) \in DOMAIN s.registry.signals THEN s
                    ELSE Restore(s, StartSignal(taken, message, Known(IF is_dynamic THEN s.registry.dynamicSignal.handlers ELSE entries, message))),
                    Tail(messages), entries)

Register(s, operation) ==
    LET registry == s.registry
        name == operation.name
        entry == [handlers |-> operation.handlers, validators |-> operation.validators]
    IN CASE operation.kind = "signal" ->
                Release([s EXCEPT !.registry.signals = (name :> entry) @@ @],
                        SelectSeq(registry.waiting, LAMBDA message : NameOf(message) = name), operation.handlers)
         [] operation.kind = "dynamicSignal" -> Release([s EXCEPT !.registry.dynamicSignal = entry], registry.waiting, <<>>)
         [] operation.kind = "update" ->
                [s EXCEPT !.registry.updates = (name :> entry) @@ @,
                          !.registry.order = IF \E i \in DOMAIN @ : @[i] = name THEN @ ELSE Append(@, name)]
         [] operation.kind = "dynamicUpdate" -> [s EXCEPT !.registry.dynamicUpdate = entry]
         [] operation.kind = "query" -> [s EXCEPT !.registry.queries = (name :> operation.handlers) @@ @]
         [] operation.kind = "dynamicQuery" -> [s EXCEPT !.registry.dynamicQuery = operation.handlers]

Then(s, promise, callback) ==
    LET created == NewPromise(s)
        p == LastPromise(created)
    IN Done(Subscribe(ParentCanceller(created, p, promise), promise, [on |-> "then", promise |-> p, scope |-> s.promises[promise].scope] @@ callback), p)

RECURSIVE Promised(_, _, _)
Promised(s, values, promises) ==
    IF values = <<>> THEN Done(s, promises)
    ELSE LET value == Head(values)
             fields == IF SubSeq(ToString(value), 1, 1) = "[" THEN DOMAIN value ELSE {}
             plain == Resolved(s, value)
         IN IF "promise" \in fields THEN Promised(s, Tail(values), Append(promises, value.promise))
            ELSE IF "scope" \in fields THEN Promised(s, Tail(values), Append(promises, s.scopes[value.scope].promise))
            ELSE Promised(plain.state, Tail(values), Append(promises, plain.value))

RECURSIVE MapEach(_, _, _, _)
MapEach(s, promises, callback, mapped) ==
    IF promises = <<>> THEN Done(s, mapped)
    ELSE LET next == Then(s, Head(promises), callback) IN MapEach(next.state, Tail(promises), callback, Append(mapped, next.value))

Map(s, operation) ==
    LET mapped == MapEach(s, operation.promises, [success |-> operation.success, failure |-> Null, keeps |-> FALSE], <<>>)
        all == Combine(mapped.state, mapped.value, operation.keys, FALSE)
    IN IF operation.promises = <<>> THEN Resolved(s, <<>>) ELSE Done(Cancelling(all.state, all.value, operation.promises, 0), all.value)

StartReduce(s, operation) ==
    LET promised == Promised(s, operation.values, <<>>)
        total == Len(promised.value) - 1
        created == NewPromise(promised.state)
        p == LastPromise(created)
        callback == [on |-> "reduce", promise |-> p, promises |-> SubSeq(promised.value, 1, total), index |-> 0, carry |-> Null,
                     reducer |-> operation.reducer, names |-> operation.names, scope |-> 0]
    IN Done(Subscribe(Cancelling(created, p, promised.value, 0), promised.value[total + 1], callback), p)

Perform(s, c, operation) ==
    CASE operation.call = "activity" -> Request(s, c, Described([command |-> "ExecuteActivity", name |-> operation.name, args |-> operation.args, wait |-> operation.wait,
                                                       attempts |-> operation.attempts, limit |-> operation.limit] @@ (IF "activityId" \in DOMAIN operation THEN [activityId |-> operation.activityId] ELSE <<>>), operation), TRUE)
      [] operation.call = "localActivity" -> Request(s, c, Described([command |-> "ExecuteLocalActivity", name |-> operation.name, args |-> operation.args, wait |-> FALSE], operation), TRUE)
      [] operation.call = "timer" -> Request(s, c, NewTimer(operation), TRUE)
      [] operation.call = "getVersion" ->
           LET id == operation.change
               version == IF id \in DOMAIN s.versions THEN s.versions[id] ELSE IF s.replay THEN -1 ELSE IF s.old THEN operation.minimum ELSE operation.maximum
               numbered == [s EXCEPT !.nextId = @ + 1]
           IN IF s.scopes[c].cancelled THEN CancelledRequest(s, c)
              ELSE IF s.replay /\ (version < operation.minimum \/ version > operation.maximum)
              THEN LET blocked == NewPromise([numbered EXCEPT !.unsupportedVersion = <<id, version, operation.minimum, operation.maximum>>]) IN Done(blocked, LastPromise(blocked))
              ELSE LET answered == Resolved([numbered EXCEPT !.versions = (id :> version) @@ @], version)
                   IN Completable(answered.state, c, answered.value, FALSE)
      [] operation.call = "upsert" -> IF ~operation.sends THEN Done(s, Null)
                                      ELSE Done(Send([(IF "field" \in DOMAIN operation THEN Upserted(s, operation) ELSE s) EXCEPT !.nextId = @ + 1],
                                                     [id |-> s.nextId + 1, command |-> operation.command]), Null)
      [] operation.call = "setDetails" -> Done([s EXCEPT !.details = operation.value], Null)
      [] operation.call = "sideEffect" -> Request(s, c, [command |-> "SideEffect", value |-> operation.value], TRUE)
      [] operation.call = "await" -> Await(s, c, operation.closures, <<>>)
      [] operation.call = "awaitWithTimeout" -> AwaitWithTimeout(s, c, operation)
      [] operation.call = "async" -> LET child == Len(s.scopes) + 1 IN
                                     Done(Start(NewScope(s, c, operation.detached, "tick", "scope", operation.closure), child), child)
      [] operation.call = "register" -> Done(Register(s, operation), Opaque)
      [] operation.call = "cancel" -> Done(CancelScope(s, operation.scope, operation.reason), Null)
      [] operation.call = "all" -> IF operation.promises = <<>> THEN Resolved(s, <<>>)
                                   ELSE Combine(s, operation.promises, operation.keys, FALSE)
      [] operation.call = "any" -> Some(s, operation.promises, operation.links, <<>>, 1)
      [] operation.call = "some" -> Some(s, operation.promises, <<>>, operation.keys, operation.count)
      [] operation.call = "race" -> LET created == NewPromise(s)
                                        p == LastPromise(created)
                                    IN Done(SubscribeEach(Cancelling(created, p, operation.promises, 0), operation.promises, [on |-> "race", promise |-> p, slot |-> 0, links |-> operation.links], 1), p)
      [] operation.call = "child" -> StartChild(s, c, operation)
      [] operation.call = "nexus" -> StartNexus(s, c, operation)
      [] operation.call = "childStub" -> LET created == NewPromise(s)
                                             fields == [id |-> 0, execution |-> LastPromise(created), result |-> 0] @@ (IF "name" \in DOMAIN operation THEN [name |-> operation.name] ELSE <<>>)
                                         IN Done([created EXCEPT !.heap = Append(@, fields)], Object(Len(s.heap) + 1))
      [] operation.call = "childResult" -> ChildResult(s, s.heap[operation.stub])
      [] operation.call = "signalExternal" ->
           ReachExternal(s, c, Described([command |-> "SignalExternalWorkflow", workflow |-> operation.workflow, name |-> operation.name, args |-> operation.args], operation))
      [] operation.call = "cancelExternal" -> ReachExternal(s, c, Described([command |-> "CancelExternalWorkflow", workflow |-> operation.workflow], operation))
      [] operation.call = "signalChild" -> SignalChild(s, c, operation)
      [] operation.call = "continueAsNew" -> Request([s EXCEPT !.scopes[c].continued = TRUE], c, [command |-> "ContinueAsNew", name |-> operation.name, args |-> operation.args], FALSE)
      [] operation.call = "clone" -> Done([s EXCEPT !.heap = Append(@, s.heap[operation.object.object])], Object(Len(s.heap) + 1))
      [] operation.call = "new" -> Done([s EXCEPT !.heap = Append(@, operation.fields)], Object(Len(s.heap) + 1))
      [] operation.call = "deferred" -> LET created == NewPromise(s) IN Done(created, LastPromise(created))
      [] operation.call = "map" -> Map(s, operation)
      [] operation.call = "reduce" -> StartReduce(s, operation)
      [] operation.call = "promised" -> Promised(s, operation.values, <<>>)
      [] operation.call = "cancelPromise" -> Done(CancelPromise(s, operation.promise), Null)
      [] operation.call = "onCancel" ->
           LET scope == s.scopes[operation.scope]
               entered == IF PropagateCancellation /\ scope.cancelled THEN [s EXCEPT !.current = operation.scope] ELSE s
           IN Done(OnCancel(entered, operation.scope, [on |-> "handler", id |-> 0, cancellable |-> TRUE, handler |-> operation.handler]), Null)
      [] operation.call = "then" -> Then(s, operation.promise, [success |-> operation.success, failure |-> operation.failure, keeps |-> operation.keeps]
                                                               @@ (IF "classes" \in DOMAIN operation THEN [classes |-> operation.classes] ELSE <<>>))
      [] operation.call = "rejected" -> Settled(s, FALSE, operation.value)
      [] operation.call = "resolved" -> Resolved(s, operation.value)
      [] operation.call = "resolve" -> Done(Settle(s, operation.promise, TRUE, operation.value), Null)

Reply(id, ok, value) ==
    IF ok THEN [event |-> "reply", id |-> id, ok |-> TRUE, value |-> (id :> value)]
    ELSE [event |-> "reply", id |-> id, ok |-> FALSE, error |-> (id :> value)]

ReplyValue(reply) == IF reply.ok THEN reply.value[reply.id] ELSE reply.error[reply.id]

NoClosure == [pc |-> "", up |-> 0, vars |-> <<>>]

SignalHandler(s, message) ==
    LET declared == Handler("signal", message)
        name == NameOf(message)
    IN IF "registry" \notin DOMAIN s THEN declared
       ELSE IF name \in DOMAIN s.registry.signals THEN Known(s.registry.signals[name].handlers, message)
       ELSE IF declared.pc = "" /\ IsKnown(s.registry.dynamicSignal.handlers, message) THEN Known(s.registry.dynamicSignal.handlers, message)
       ELSE declared

UpdateHandler(s, message) ==
    LET declared == [handler |-> Handler("update", message), validator |-> Validator(message)]
        name == NameOf(message)
        Registered(entry) == [handler |-> Known(entry.handlers, message),
                              validator |-> IF IsKnown(entry.validators, message) THEN Known(entry.validators, message) ELSE NoClosure]
    IN IF "registry" \notin DOMAIN s THEN declared
       ELSE IF name \in DOMAIN s.registry.updates THEN Registered(s.registry.updates[name])
       ELSE IF declared.handler.pc = "" /\ IsKnown(s.registry.dynamicUpdate.handlers, message) THEN Registered(s.registry.dynamicUpdate)
       ELSE declared

RECURSIVE Listing(_)
Listing(names) == IF names = <<>> THEN "" ELSE Head(names) \o (IF Len(names) = 1 THEN "" ELSE " " \o Listing(Tail(names)))

UnknownUpdate(s, message) ==
    Throwable("LogicException", "unknown update method " \o NameOf(message) \o ". KnownUpdateNames=[" \o Listing(s.registry.order) \o "]", Null)

StartSignalOrWait(s, message) ==
    LET handler == SignalHandler(s, message) IN
    IF handler.pc = "" THEN [s EXCEPT !.registry.waiting = Append(@, message)] ELSE StartSignal(s, message, handler)

StartUpdate(s, event) ==
    LET c == Len(s.scopes) + 1
        found == UpdateHandler(s, event.message)
        validated == IF found.handler.pc = "" THEN [state |-> s, ok |-> FALSE, value |-> UnknownUpdate(s, event.message)]
                     ELSE IF s.replay \/ found.validator.pc = "" THEN [state |-> s, ok |-> TRUE, value |-> Null]
                     ELSE LET run == Step(NewScope([s EXCEPT !.current = 1], 0, TRUE, "tick", "validator", found.validator), c)
                              promise == run.promises[run.scopes[c].promise]
                              is_read_only == run.out = s.out /\ SubSeq(run.heap, 1, Len(s.heap)) = s.heap /\ promise.status /= "pending"
                                              /\ ("registry" \in DOMAIN s => run.registry = s.registry)
                          IN [state |-> GuessesOf(s, run), ok |-> (IsAsked(run) \/ Assert(is_read_only, "The validator changes the workflow.")) /\ promise.status = "fulfilled", value |-> promise.value]
        accepted == Send(validated.state, [command |-> "UpdateValidated", update |-> event.update])
        opened == WithPolicy(NewScope(accepted, 1, TRUE, "tick", "update", found.handler), event.message)
    IN IF ~validated.ok THEN Send(validated.state, [command |-> "UpdateValidated", update |-> event.update, failure |-> validated.value])
       ELSE Start(Subscribe(opened, opened.scopes[c].promise, [on |-> "updated", scope |-> c, update |-> event.update]), c)

Acknowledge(s) == Send(s, [command |-> "Ack"])

Doubted(s, reply) ==
    IF reply.ok \/ reply.id \notin DOMAIN s.operations THEN s
    ELSE LET operation == s.operations[reply.id]
             error == ReplyValue(reply)
         IN IF "place" \in DOMAIN operation /\ IsUnknown(error, "unknownKind")
            THEN Noticed(s, [event |-> "choice", answer |-> error.class, reason |-> error.unknownKind] @@ operation.place)
            ELSE s

Dispatch(s, event) ==
    CASE event.event = "start" -> LET opened == NewScope([s EXCEPT !.old = "old" \in DOMAIN event], 0, FALSE, "tick", "main", Handler("workflow", event))
                                      ready == Subscribe(opened, opened.scopes[1].promise, [on |-> "complete"])
                                  IN Acknowledge(Step([ready EXCEPT !.current = 1], 1))
      [] event.event = "signal" -> Acknowledge(StartSignalOrWait(s, event.message))
      [] event.event = "cancel" -> Acknowledge(CancelScope(s, 1, Null))
      [] event.event = "update" -> StartUpdate(s, event)
      [] event.event = "reply" -> IF event.id \in DOMAIN s.requests
                                  THEN Settle([Doubted(s, event) EXCEPT !.requests = Omit(@, event.id)], s.requests[event.id], event.ok, ReplyValue(event))
                                  ELSE Send(s, [command |-> "UndefinedResponse"])

RECURSIVE DispatchEach(_, _), Drain(_), CancelOperations(_, _)

DispatchEach(s, events) == IF events = <<>> THEN Tick(s) ELSE DispatchEach(Restore(s, Dispatch(s, Head(events))), Tail(events))

Sent(command) == [field \in DOMAIN command \ {"attempts", "limit", "limits", "place"} |-> command[field]]

Flush(s) ==
    LET flushed == DispatchEach([s EXCEPT !.replies = <<>>], s.replies) IN
    [flushed EXCEPT !.pipeline = @ \o flushed.out, !.commands = Append(@, [i \in DOMAIN flushed.out |-> Sent(flushed.out[i])]), !.out = <<>>]

Operation(command, kind) == Described([kind |-> kind, name |-> IF "name" \in DOMAIN command THEN command.name ELSE "", args |-> IF "args" \in DOMAIN command THEN command.args ELSE <<>>,
                             wait |-> IF "wait" \in DOMAIN command THEN command.wait ELSE FALSE, status |-> "open", cancelled |-> FALSE, executed |-> 0,
                             attempts |-> IF "attempts" \in DOMAIN command THEN command.attempts ELSE 0, limit |-> IF "limit" \in DOMAIN command THEN command.limit ELSE <<>>]
                            @@ (IF "activityId" \in Details /\ "activityId" \in DOMAIN command THEN [activityId |-> command.activityId]
                                ELSE IF kind = "childSignal" THEN IF "child" \in DOMAIN command THEN [child |-> command.child] ELSE [workflow |-> command.workflow]
                                ELSE IF kind = "nexus" THEN [cancellation |-> command.cancellation, due |-> 0]
                                ELSE IF "abandoned" \in DOMAIN command THEN [abandoned |-> TRUE] ELSE <<>>), command)

Track(s, command, kind) == [s EXCEPT !.operations = (command.id :> Operation(command, kind)) @@ @, !.live = @ \cup {command.id}]

Both(s, events, reply) ==
    LET start == reply.id + 1
        is_first == start \in s.live /\ \A i \in DOMAIN events : events[i].event = "reply" => events[i].id /= start
        kind == IF is_first THEN s.operations[start].kind ELSE ""
    IN CASE kind = "nexusStart" -> <<Reply(start, reply.ok, IF reply.ok THEN [async |-> FALSE, token |-> ""] ELSE reply.error[reply.id]), reply>>
         [] kind = "childStart" -> <<Reply(start, TRUE, Null), reply>>
         [] s.operations[reply.id].kind = "childStart" /\ ~reply.ok -> <<Reply(reply.id - 1, FALSE, reply.error[reply.id]), reply>>
         [] OTHER -> <<reply>>

Due(s) == {id \in s.live : s.operations[id].kind = "nexus" /\ s.operations[id].due > 0}

IsNew(s, id) == \E i \in DOMAIN s.commands : \E j \in DOMAIN s.commands[i] : "id" \in DOMAIN s.commands[i][j] /\ s.commands[i][j].id = id

ClosedWithStart(s, id) ==
    LET ended == {id, id + 1} \cap s.live IN
    [s EXCEPT !.live = @ \ ended,
              !.operations = [other \in DOMAIN s.operations |->
                  IF other \in ended THEN [s.operations[other] EXCEPT !.status = "cancelled", !.cancelled = TRUE] ELSE s.operations[other]]]

CancelNexus(s, id) ==
    LET cancellation == s.operations[id].cancellation
        closed == ClosedWithStart(s, id)
    IN IF cancellation = "Abandon" THEN closed
       ELSE IF IsNew(s, id) THEN [closed EXCEPT !.replies = @ \o Both(s, <<>>, Reply(id, FALSE, Canceled("canceled")))]
       ELSE [s EXCEPT !.operations[id].cancelled = TRUE, !.operations[id].due = IF cancellation = "TryCancel" THEN Cardinality(Due(s)) + 1 ELSE 0]

CancelOperations(s, ids) ==
    IF ids = <<>> THEN s
    ELSE LET id == Head(ids) IN
         CancelOperations(
             IF id \notin DOMAIN s.operations \/ s.operations[id].status /= "open" \/ s.operations[id].cancelled
                \/ s.operations[id].kind \in {"nexusStart", "childStart", "childSignal", "externalCancel"} THEN s
             ELSE IF s.operations[id].kind = "nexus" THEN CancelNexus(s, id)
             ELSE IF s.operations[id].kind = "child" /\ IsNew(s, id) THEN ClosedWithStart(s, id)
             ELSE IF s.operations[id].kind = "child" \/ s.operations[id].wait THEN [s EXCEPT !.operations[id].cancelled = TRUE]
             ELSE [s EXCEPT !.operations[id].status = "cancelled", !.operations[id].cancelled = TRUE, !.live = @ \ {id},
                            !.replies = Append(@, Reply(id, FALSE, Canceled("canceled")))],
             Tail(ids))

End(s, status, result) == [s EXCEPT !.status = status, !.result = result, !.pipeline = <<>>, !.replies = <<>>]

Concluded(s, command, success, failure) ==
    [s EXCEPT !.updates[command.update] = [@ EXCEPT !.status = IF "failure" \in DOMAIN command THEN failure ELSE success,
                                                    !.result = IF "result" \in DOMAIN command THEN command.result ELSE Null]]

OrderedTimers(s) == {id \in s.live : "overtakes" \in DOMAIN s.operations[id]}

IsNotLonger(a, b, seconds) == a.seconds < b.seconds - seconds \/ (a.seconds = b.seconds - seconds /\ a.milliseconds <= b.milliseconds)

TrackTimer(s, command) ==
    LET tracked == Track(s, command, "timer")
        overtaken == {id \in OrderedTimers(s) : IsNew(s, id) /\ IsNotLonger(command, s.operations[id], 1)}
        order == [seconds |-> command.seconds, milliseconds |-> command.milliseconds, overtakes |-> overtaken]
    IN IF ~KnownDuration(command) \/ ComparesHistories(s) THEN tracked ELSE [tracked EXCEPT !.operations[command.id] = order @@ @]

Handle(s, command) ==
    CASE command.command = "ExecuteActivity" -> Track(s, command, "activity")
      [] command.command = "ExecuteLocalActivity" -> Track(s, command, "localActivity")
      [] command.command = "NewTimer" ->
           IF ~KnownDuration(command) \/ command.seconds > 0 \/ command.milliseconds > 0 THEN TrackTimer(s, command)
           ELSE Flush([s EXCEPT !.replies = Append(@, IF command.seconds = 0 /\ command.milliseconds = 0 THEN Reply(command.id, TRUE, <<>>)
                                                      ELSE Reply(command.id, FALSE, Throwable("ApplicationFailure", NegativeDuration(command.seconds, command.milliseconds), Null)))])
      [] command.command = "ExecuteChildWorkflow" -> Track(s, command, "child")
      [] command.command = "GetChildWorkflowExecution" -> [s EXCEPT !.operations = (command.id :> [Operation(command, "childStart") EXCEPT !.args = <<command.child>>]) @@ @,
                                                                !.live = @ \cup {command.id}]
      [] command.command = "ExecuteNexusOperation" -> Track(s, command, "nexus")
      [] command.command = "GetNexusOperationStarted" -> Track(s, command, "nexusStart")
      [] command.command = "SignalExternalWorkflow" -> Track(s, command, "childSignal")
      [] command.command = "CancelExternalWorkflow" -> Track(s, command, "externalCancel")
      [] command.command = "SideEffect" ->
           LET value == IF s.effects = <<>> THEN command.value ELSE Head(s.effects).value
           IN Flush([s EXCEPT !.effects = IF @ = <<>> THEN @ ELSE Tail(@), !.replies = Append(@, Reply(command.id, TRUE, value))])
      [] command.command = "Cancel" -> LET cancelled == CancelOperations(s, command.ids) IN
                                       Flush([cancelled EXCEPT !.replies = Append(@, Reply(command.id, TRUE, Null))])
      [] command.command = "CompleteWorkflow" -> IF "failure" \notin DOMAIN command THEN End(s, "completed", command.result)
                                                 ELSE End(s, IF command.failure.class = "CanceledFailure" THEN "cancelled" ELSE "failed", command.failure)
      [] command.command = "ContinueAsNew" -> End(s, "continued", command.args)
      [] command.command = "Panic" -> End(s, "stuck", command.failure)
      [] command.command = "UndefinedResponse" -> End(s, "stuck", Null)
      [] command.command = "UpdateValidated" /\ "updates" \in DOMAIN s -> Concluded(s, command, "accepted", "rejected")
      [] command.command = "UpdateCompleted" /\ "updates" \in DOMAIN s -> Concluded(s, command, "completed", "failed")
      [] OTHER -> s

Drain(s) ==
    IF s.pipeline = <<>> THEN s
    ELSE Drain(Handle([s EXCEPT !.pipeline = Tail(@)], Head(s.pipeline)))

Answer(s, event) ==
    IF event.event /= "reply" THEN s
    ELSE [s EXCEPT !.operations[event.id].status = IF event.ok THEN "completed" ELSE "failed", !.live = @ \ {event.id},
                   !.operations[event.id].executed = IF event.ok THEN @ + 1 ELSE @]

RECURSIVE AnswerEach(_, _)
AnswerEach(s, events) == IF events = <<>> THEN s ELSE AnswerEach(Answer(s, Head(events)), Tail(events))

IsMessage(event) == event.event \in {"signal", "update"}

Messages(events) == Len(SelectSeq(events, IsMessage))

Holds(events, kinds) == \E i \in 1..Len(events) : events[i].event \in kinds

Count(received, events) ==
    [label \in DOMAIN received |->
        [received[label] EXCEPT !.count = @ + Len(SelectSeq(events, LAMBDA event : IsMessage(event) /\ Matches(event.message, received[label].pattern)))]]

Logged(updates, events) ==
    LET positions == {i \in 1..Len(events) : events[i].event = "update"}
    IN IF positions = {} THEN updates
       ELSE [id \in {events[i].update : i \in positions} |->
                [message |-> events[CHOOSE i \in positions : events[i].update = id].message, status |-> "received", result |-> Null]] @@ updates

Arrived(events) == {events[i].message : i \in {i \in 1..Len(events) : IsMessage(events[i])}}

Received(s, events) ==
    LET received == [AnswerEach(s, events) EXCEPT !.replies = events, !.commands = <<>>, !.status = "running",
                                                  !.messages = @ + Messages(events), !.cancelRequested = @ \/ Holds(events, {"cancel"})]
        arrived == IF "arrived" \in DOMAIN s THEN [received EXCEPT !.arrived = @ \cup Arrived(events)] ELSE received
        counted == IF "received" \in DOMAIN s THEN [arrived EXCEPT !.received = Count(@, events)] ELSE arrived
    IN IF "updates" \in DOMAIN s THEN [counted EXCEPT !.updates = Logged(@, events)] ELSE counted

Run(s, events) ==
    LET ready == IF "versionMarkers" \in DOMAIN s /\ s.versionMarkers /= <<>>
                 THEN [s EXCEPT !.versions = Head(s.versionMarkers) @@ @, !.versionMarkers = Tail(@)]
                 ELSE s
        task == Received(ready, events)
        replies == Cardinality({id \in DOMAIN task.operations : task.operations[id].status /= "open"})
        time == 1 + task.messages + replies + (IF task.cancelRequested THEN 1 ELSE 0)
    IN [Drain(Flush([task EXCEPT !.time = time])) EXCEPT !.time = 0]

MaxAnswers == 16

RECURSIVE Tried(_, _, _)
Tried(s, events, tape) ==
    LET after == Run([s EXCEPT !.tape = tape], events) IN
    IF after.cut /= {} THEN <<[s EXCEPT !.cut = after.cut, !.commands = <<>>, !.choices = after.choices]>>
    ELSE IF ~after.asked THEN <<[after EXCEPT !.answers = <<>>]>>
    ELSE IF Assert(Len(tape) < MaxAnswers, "One workflow task has more than " \o ToString(MaxAnswers) \o " conditions on data that the model does not know. Make sure that each loop of the task has an end.")
         THEN Tried(s, events, Append(tape, TRUE)) \o Tried(s, events, Append(tape, FALSE))
         ELSE <<>>

Runs(s, events) == Tried(s, events, <<>>)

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

ChildStarted(s, id) == \E start \in DOMAIN s.operations :
    s.operations[start].kind = "childStart" /\ s.operations[start].args = <<id>> /\ s.operations[start].status = "completed"

IsDetached(s, id) == "abandoned" \in DOMAIN s.operations[id] /\ ChildStarted(s, id)

NexusReplies(id, operation) ==
    {Reply(id, TRUE, value) : value \in Results(operation.name)}
    \cup {Reply(id, FALSE, Unsuccessful(error)) : error \in ErrorsOf(operation) \cup (IF operation.cancelled THEN {Canceled("")} ELSE {})}
    \cup (IF operation.cancelled /\ operation.cancellation = "WaitRequested" THEN {Reply(id, FALSE, Canceled("canceled"))} ELSE {})

OperationReplies(s, id) ==
    LET operation == s.operations[id] IN
    IF operation.status /= "open" THEN {}
    ELSE CASE operation.kind = "activity" -> ActivityReplies(id, operation)
           [] operation.kind = "localActivity" -> {Reply(id, TRUE, value) : value \in Results(operation.name)}
                                                  \cup {Reply(id, FALSE, error) : error \in ErrorsOf(operation)}
           [] operation.kind = "child" -> ChildReplies(id, operation)
           [] operation.kind = "childStart" -> {Reply(id, TRUE, Null)} \cup {Reply(id, FALSE, Wrapped("ChildWorkflowFailure", error)) : error \in StartErrors(s.operations[id - 1])}
           [] operation.kind = "childSignal" -> Answers(id, operation.name, operation)
           [] operation.kind = "externalCancel" -> Answers(id, "CancelExternalWorkflow", operation)
           [] operation.kind = "nexus" -> IF operation.due > 0 THEN {} ELSE NexusReplies(id, operation)
           [] operation.kind = "nexusStart" -> IF s.operations[id - 1].due > 0 THEN {} ELSE {Reply(id, TRUE, [async |-> TRUE, token |-> "token-" \o ToString(id - 1)])}
           [] OTHER -> {Reply(id, TRUE, <<>>)}

Named(operation, error) ==
    LET names == CASE error.class = "ActivityFailure" -> [activityType |-> operation.name, activityId |-> IF "activityId" \in DOMAIN operation THEN operation.activityId ELSE Opaque]
                   [] error.class = "ChildWorkflowFailure" -> [workflowType |-> operation.name]
                   [] OTHER -> <<>>
        asked == DOMAIN names \cap Details
    IN IF asked = {} THEN error ELSE [name \in asked |-> names[name]] @@ error

NamedReplies(s, id) ==
    {IF reply.ok THEN reply ELSE [reply EXCEPT !.error[id] = Named(s.operations[id], @)] : reply \in OperationReplies(s, id)}

Replies(s) == UNION {IF Details = {} THEN OperationReplies(s, id) ELSE NamedReplies(s, id) : id \in s.live}

Closed(s) == s.status \notin {"new", "running"}

Losable(s) ==
    IF Closed(s) \/ Cut(s) \/ s.lost >= LostAttempts THEN {}
    ELSE {id \in s.live : s.operations[id].kind \in {"activity", "localActivity"} /\ HasAttempt(s.operations[id])}

UpdateId(number) == "update-" \o ToString(number)

FiresFirst(s, a, b) == IF a < b THEN IsNotLonger(s.operations[a], s.operations[b], 0) ELSE b \in s.operations[a].overtakes

IsAnswered(events, id) == \E i \in 1..Len(events) : events[i].event = "reply" /\ events[i].id = id

IsTooEarly(s, events, id) ==
    LET timers == OrderedTimers(s) IN id \in timers /\ \E other \in timers \ {id} : ~IsAnswered(events, other) /\ FiresFirst(s, other, id)

KeepsNamesTogether(events, update) ==
    LET same == {i \in DOMAIN events : events[i].event = "update" /\ DOMAIN events[i].message = DOMAIN update.message}
    IN same = {} \/ Len(events) \in same

Candidates(s, events) ==
    LET number == s.messages + Messages(events) + 1
        Deliverable(messages) ==
            IF number <= MaxMessages THEN messages
            ELSE IF "arrived" \in DOMAIN s THEN {message \in messages : message.message \notin s.arrived \cup Arrived(events)}
            ELSE {}
        early == ~Holds(events, {"reply", "update"})
        IsLocal(event) == event.event = "reply" /\ s.operations[event.id].kind = "localActivity"
    IN IF \E i \in DOMAIN events : IsLocal(events[i]) THEN {}
       ELSE
       (IF early THEN Deliverable(Signals) ELSE {})
       \cup (IF early /\ Cancellable /\ ~s.cancelRequested /\ ~Holds(events, {"cancel"}) THEN {[event |-> "cancel"]} ELSE {})
       \cup (IF Holds(events, {"update"}) THEN {}
             ELSE {reply \in Replies(s) : (IsLocal(reply) => events = <<>>) /\ ~IsAnswered(events, reply.id) /\ ~IsTooEarly(s, events, reply.id)})
       \cup {[update |-> UpdateId(number)] @@ update : update \in {other \in Deliverable(Updates) : KeepsNamesTogether(events, other)}}

Occurred(s, events, event) == IF event.event = "reply" THEN Both(s, events, event) ELSE <<event>>

RECURSIVE DueReplies(_, _)
DueReplies(s, number) ==
    IF number > Cardinality(Due(s)) THEN <<>>
    ELSE LET id == CHOOSE id \in Due(s) : s.operations[id].due = number IN
         Both(s, <<>>, Reply(id, FALSE, Canceled("canceled"))) \o DueReplies(s, number + 1)

Placed(events, due) ==
    LET early == Len(SelectSeq(events, LAMBDA event : event.event \in {"signal", "cancel"})) IN
    SubSeq(events, 1, early) \o due \o SubSeq(events, early + 1, Len(events))

RECURSIVE Extended(_, _, _)
Extended(s, batches, size) ==
    IF size = 0 THEN batches
    ELSE batches \cup Extended(s, UNION {{events \o Occurred(s, events, event) : event \in Candidates(s, events)} : events \in batches}, size - 1)

Started == IF Tuples = {} THEN {[event |-> "start"]} ELSE {[event |-> "start", arguments |-> name] : name \in Tuples}

Starts == IF MinimumVersions THEN {start @@ [old |-> TRUE] : start \in Started} ELSE Started

Batches(s) ==
    IF Closed(s) \/ Cut(s) THEN {}
    ELSE IF s.status = "new" THEN Extended(s, {<<start>> : start \in Starts}, BatchSize - 1)
    ELSE IF Due(s) = {} THEN Extended(s, {<<>>}, BatchSize) \ {<<>>}
    ELSE {Placed(events, DueReplies(s, 1)) : events \in Extended(s, {<<>>}, BatchSize)}
====

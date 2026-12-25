---- MODULE MergedRuntime ----
EXTENDS WorkflowRuntime

CONSTANTS Live, Shared, Counted, Lasting, OwnAnswers, Counters, Choosing

First(value) == SubSeq(ToString(value), 1, 1)

StartsWith(text, part) == Len(part) <= Len(text) /\ SubSeq(text, 1, Len(part)) = part

IsToken(value) == StartsWith(value, "token-")

Token(id) == "token-" \o ToString(id)

Origins(slots) == slots /= <<>> /\ First(slots[1]) = "[" /\ DOMAIN slots[1] = {"promise"}

IsStub(object) == "U_stub" \in DOMAIN object

RECURSIVE Refs(_, _)
Refs(s, value) ==
    IF value = Null THEN {} ELSE
    LET first == First(value) IN
    IF first = "\"" THEN IF IsToken(value) THEN {<<"operation", id>> : id \in {id \in DOMAIN s.operations : Token(id) = value}} ELSE {}
    ELSE IF first = "<" THEN (UNION {Refs(s, value[i]) : i \in DOMAIN value})
    ELSE IF first /= "[" THEN {}
    ELSE LET names == DOMAIN value IN
         CASE "class" \in names -> (UNION {Refs(s, value[name]) : name \in names})
           [] "object" \in names -> {<<"object", value.object>>}
           [] "promise" \in names -> {<<"promise", value.promise>>} \cup (IF "token" \in names THEN Refs(s, value.token) ELSE {})
           [] "deferred" \in names -> {<<"promise", value.deferred>>}
           [] "scope" \in names -> {<<"scope", value.scope>>}
           [] "time" \in names -> {<<"time", value.time>>}
           [] {"up", "vars"} \subseteq names -> {<<"scope", value.up>>} \cup (UNION {Refs(s, value.vars[name]) : name \in DOMAIN value.vars})
           [] OTHER -> (UNION {Refs(s, value[name]) : name \in names})

HookRefs(s, hook) ==
    IF hook.on = "handler" THEN Refs(s, hook.handler)
    ELSE {<<IF hook.on = "scope" THEN "scope" ELSE IF hook.on = "await" THEN "promise" ELSE "operation", hook.id>>}

CallbackRefs(s, callback) ==
    (UNION {CASE field \in {"promise", "start", "result"} -> {<<"promise", callback[field]>>}
             [] field = "scope" -> {<<"scope", callback.scope>>}
             [] field = "stub" -> {<<"object", callback.stub>>}
             [] field = "timer" -> {<<"operation", callback.timer>>}
             [] field = "hook" -> HookRefs(s, callback.hook)
             [] field \in {"links", "promises"} -> {<<"promise", callback[field][i]>> : i \in DOMAIN callback[field]}
             [] field \in {"success", "failure", "value", "carry", "reducer"} -> Refs(s, callback[field])
             [] OTHER -> {} : field \in DOMAIN callback})

OperationRefs(s, id) ==
    LET operation == s.operations[id] IN
    CASE operation.kind = "childStart" -> {<<"operation", operation.args[1]>>}
      [] operation.kind = "childSignal" /\ "child" \in DOMAIN operation -> {<<"operation", operation.child>>}
      [] operation.kind = "child" ->
           {<<"operation", start>> : start \in {start \in DOMAIN s.operations : s.operations[start].kind = "childStart" /\ s.operations[start].args = <<id>>}}
      [] operation.kind = "nexus" -> {<<"operation", id + 1>>}
      [] operation.kind = "nexusStart" -> {<<"operation", id - 1>>}
      [] OTHER -> {}

CancellerRefs(s, p) ==
    IF "cancellers" \notin DOMAIN s THEN {}
    ELSE {<<"scope", c>> : c \in {c \in DOMAIN s.scopes : s.scopes[c].kind \in {"scope", "callback"} /\ s.scopes[c].promise = p}}
         \cup (IF p \notin DOMAIN s.cancellers THEN {}
               ELSE {<<"promise", s.cancellers[p].parent>>} \cup {<<"promise", s.cancellers[p].targets[i]>> : i \in DOMAIN s.cancellers[p].targets})

EntriesRefs(s, entries) == UNION {Refs(s, entries[i].closure) : i \in DOMAIN entries}

HandlerRefs(s, entry) == EntriesRefs(s, entry.handlers) \cup EntriesRefs(s, entry.validators)

RegistryRefs(s) ==
    IF "registry" \notin DOMAIN s THEN {}
    ELSE LET registry == s.registry IN
         HandlerRefs(s, registry.dynamicSignal) \cup HandlerRefs(s, registry.dynamicUpdate) \cup Refs(s, registry.dynamicQuery)
         \cup (UNION {HandlerRefs(s, registry.signals[name]) : name \in DOMAIN registry.signals})
         \cup (UNION {HandlerRefs(s, registry.updates[name]) : name \in DOMAIN registry.updates})
         \cup (UNION {Refs(s, registry.queries[name]) : name \in DOMAIN registry.queries})

RefsOf(s, ref) ==
    LET n == ref[2] IN
    CASE ref[1] = "scope" ->
           LET scope == s.scopes[n] IN
           {<<"promise", scope.promise>>, <<"scope", scope.up>>} \cup Refs(s, scope.error) \cup Refs(s, scope.cancelReason)
           \cup (UNION {Refs(s, scope.vars[name]) : name \in DOMAIN scope.vars}) \cup (UNION {HookRefs(s, scope.onCancel[i]) : i \in DOMAIN scope.onCancel})
      [] ref[1] = "promise" ->
           LET promise == s.promises[n] IN
           {<<"scope", promise.scope>>} \cup Refs(s, promise.value) \cup Refs(s, promise.slots)
           \cup (UNION {CallbackRefs(s, promise.then[i]) : i \in DOMAIN promise.then}) \cup CancellerRefs(s, n)
      [] ref[1] = "object" ->
           LET object == s.heap[n] IN
           IF IsStub(object) THEN {<<"operation", object.id>>, <<"promise", object.execution>>, <<"promise", object.result>>}
           ELSE (UNION {Refs(s, object[name]) : name \in DOMAIN object})
      [] ref[1] = "operation" ->
           (IF n \in DOMAIN s.requests THEN {<<"promise", s.requests[n]>>} ELSE {}) \cup (IF n \in DOMAIN s.operations THEN OperationRefs(s, n) ELSE {})
      [] OTHER -> {}

RECURSIVE Reached(_, _, _)
Reached(s, found, front) ==
    LET next == {ref \in (UNION {RefsOf(s, ref) : ref \in front}) : ref[2] /= 0} \ found IN
    IF next = {} THEN found ELSE Reached(s, found \cup next, next)

Remembers(s) == "rejected" \in DOMAIN s /\ ~Closed(s)

Unfinished(s, scope) == scope.kind \in {"signal", "update"} /\ s.promises[scope.promise].status = "pending"

EntryRefs(s, entry) ==
    CASE entry.do = "start" -> {}
      [] entry.do = "resume" -> {<<"scope", entry.target>>} \cup Refs(s, entry.value)
      [] entry.do = "settle" -> {<<"promise", entry.target>>, <<"scope", entry.scope>>} \cup Refs(s, entry.value)

Roots(s) ==
    {<<"scope", c>> : c \in {c \in DOMAIN s.scopes : Unfinished(s, s.scopes[c]) \/ (c = 1 /\ ~Closed(s)) \/ (Remembers(s) /\ IsCancellation(s.scopes[c].error))}}
    \cup (UNION {{<<"promise", s.awaits[i].promise>>} \cup Refs(s, s.awaits[i].closure) : i \in DOMAIN s.awaits})
    \cup (IF Closed(s) THEN {<<"operation", id>> : id \in {id \in DOMAIN s.operations : s.operations[id].status = "open"}}
          ELSE {<<"object", 1>>} \cup {<<"operation", id>> : id \in s.live}
               \cup RegistryRefs(s)
               \cup (UNION {UNION {EntryRefs(s, s.loop[layer][i]) : i \in DOMAIN s.loop[layer]} : layer \in DOMAIN s.loop}))

LiveAt(pc) == IF pc \in DOMAIN Live THEN Live[pc] ELSE {}

LiveIn(scope) == LiveAt(scope.wait.next) \cup LiveAt(scope.wait.catch)

Emptied(name) == IF name \in DOMAIN Counters THEN Counters[name] ELSE Null

NoWait == [next |-> "", catch |-> "", into |-> ""]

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

DeadError(s, c) ==
    LET error == s.scopes[c].error
        handled == {other \in DOMAIN s.scopes : s.scopes[other].closed /\ IsCancellation(s.scopes[other].error)}
    IN IF Remembers(s) /\ IsCancellation(error) /\ (~s.scopes[c].closed \/ \A other \in handled : c <= other) THEN Canceled("") ELSE Null

TrimmedScope(s, c) ==
    LET scope == s.scopes[c] IN
    IF Closed(s) THEN [scope EXCEPT !.pc = "", !.wait = NoWait, !.error = Null, !.cancelReason = Null, !.vars = <<>>, !.up = 0, !.onCancel = <<>>]
    ELSE IF ~scope.closed /\ scope.wait.next = "" THEN scope
    ELSE LET names == Shared \cup (IF scope.closed THEN {} ELSE LiveIn(scope)) IN
         [scope EXCEPT !.pc = "", !.wait = IF scope.closed THEN NoWait ELSE @, !.error = IF "error" \in names THEN @ ELSE DeadError(s, c),
                       !.vars = [name \in DOMAIN @ |-> IF name \in names /\ name \notin DOMAIN Counters THEN @[name] ELSE Emptied(name)]]

TrimmedPromise(s, promise) ==
    IF Closed(s) THEN [promise EXCEPT !.value = Null, !.then = <<>>, !.slots = <<>>, !.left = 0, !.scope = 0]
    ELSE IF promise.status = "pending" THEN promise
    ELSE [promise EXCEPT !.left = 0, !.slots = IF Origins(@) THEN @ ELSE <<>>]

TimerOrder == {"seconds", "milliseconds", "overtakes"}

TrimmedOperation(s, id) ==
    LET operation == s.operations[id] IN
    CASE Closed(s) -> [kind |-> "", name |-> operation.name, status |-> IF operation.kind = "timer" \/ IsDetached(s, id) THEN "completed" ELSE operation.status]
      [] operation.kind = "childStart" -> operation
      [] "overtakes" \in DOMAIN operation ->
           IF id \in s.live THEN [operation EXCEPT !.overtakes = @ \cap s.live]
           ELSE [field \in DOMAIN operation \ TimerOrder |-> operation[field]]
      [] OTHER -> [operation EXCEPT !.args = <<>>]

FinalAwaits(s) ==
    LET dropped == {i \in DOMAIN s.awaits : ~IsYielded(s, s.awaits[i].promise)}
        first == CHOOSE i \in dropped : \A other \in dropped : i <= other
    IN IF s.status \notin {"completed", "continued"} \/ dropped = {} THEN <<>> ELSE <<[s.awaits[first] EXCEPT !.closure = Null]>>

FinalResult(s) == IF s.status \in {"failed", "cancelled"} /\ "rejected" \in DOMAIN s /\ s.rejected /= "" THEN s.result ELSE Null

Late(s, field) ==
    CASE field = "cancellers" -> IF Closed(s) THEN <<>> ELSE [p \in {p \in DOMAIN s.cancellers : s.promises[p].status = "pending"} |-> s.cancellers[p]]
      [] field = "abandoned" -> [s.abandoned EXCEPT !.scopes = {c \in @ : Unfinished(s, s.scopes[c])}]
      [] field = "rejected" -> IF s.status \in {"completed", "continued"} THEN "" ELSE s.rejected
      [] field \in {"registry", "details", "memo", "searchAttributes", "typedSearchAttributes"} /\ Closed(s) -> <<>>
      [] OTHER -> s[field]

WithoutDeadFields(s) == [field \in DOMAIN s |-> Late(s, field)]

Trimmed(s) ==
    [WithoutDeadFields(s) EXCEPT !.scopes = [c \in DOMAIN @ |-> LET scope == TrimmedScope(s, c) IN [scope EXCEPT !.onCancel = WithoutRepeats(s, @)]], !.promises = [p \in DOMAIN @ |-> TrimmedPromise(s, @[p])],
              !.operations = [id \in DOMAIN @ |-> TrimmedOperation(s, id)], !.commands = <<>>, !.result = IF Closed(s) THEN FinalResult(s) ELSE Null,
              !.requests = IF Closed(s) THEN <<>> ELSE @, !.awaits = IF Closed(s) THEN FinalAwaits(s) ELSE @, !.live = IF Closed(s) THEN {} ELSE @,
              !.loop = IF Closed(s) THEN [signal |-> <<>>, tick |-> <<>>] ELSE @, !.messages = IF Closed(s) THEN 0 ELSE @,
              !.versions = IF Closed(s) THEN <<>> ELSE @]

CanRead(scope, name) == ~scope.closed /\ (scope.wait.next = "" \/ name \in LiveIn(scope))

IsLiveAnswer(s, key) ==
    LET name == "?" \o key[2] IN
    CASE name \in Lasting -> TRUE
      [] key[1] = 0 -> \E c \in DOMAIN s.scopes : CanRead(s.scopes[c], name)
      [] name \in OwnAnswers -> CanRead(s.scopes[key[1]], name)
      [] OTHER -> \E i \in DOMAIN s.awaits : s.awaits[i].promise = key[1]

MovedKey(m, key) == IF key[1] = 0 THEN key ELSE <<IF "?" \o key[2] \in OwnAnswers THEN m.scope[key[1]] ELSE m.promise[key[1]], key[2], key[3]>>

MovedAnswers(m, s) ==
    LET keys == {key \in DOMAIN s.remembered : IsLiveAnswer(s, key)} IN
    [moved \in {MovedKey(m, key) : key \in keys} |-> s.remembered[CHOOSE key \in keys : MovedKey(m, key) = moved]]

Kept(s) == LET roots == {ref \in Roots(s) : ref[2] /= 0} IN Reached(s, roots, roots)

Numbers(kept, kind) == {ref[2] : ref \in {ref \in kept : ref[1] = kind}}

Ordered(numbers, size) == SelectSeq([i \in 1..size |-> i], LAMBDA i : i \in numbers)

KeptOperations(s) == Ordered(Numbers(Kept(Trimmed(s)), "operation") \cap DOMAIN s.operations, s.nextId)

Ranks(numbers) == [n \in numbers |-> Cardinality(numbers \cap (1..n))]

New(ranks, n) == IF n \in DOMAIN ranks THEN ranks[n] ELSE 0

RECURSIVE Moved(_, _)
Moved(m, value) ==
    IF value = Null THEN Null ELSE
    LET first == First(value) IN
    IF first = "\"" THEN IF IsToken(value) /\ \E id \in DOMAIN m.operation : Token(id) = value
                         THEN Token(m.operation[CHOOSE id \in DOMAIN m.operation : Token(id) = value]) ELSE value
    ELSE IF first = "<" THEN [i \in DOMAIN value |-> Moved(m, value[i])]
    ELSE IF first /= "[" THEN value
    ELSE LET names == DOMAIN value IN
         CASE "class" \in names -> [name \in names |-> Moved(m, value[name])]
           [] "object" \in names -> [value EXCEPT !.object = m.object[@]]
           [] "promise" \in names -> [name \in names |-> IF name = "promise" THEN m.promise[value.promise] ELSE Moved(m, value[name])]
           [] "deferred" \in names -> [value EXCEPT !.deferred = m.promise[@]]
           [] "scope" \in names -> [value EXCEPT !.scope = m.scope[@]]
           [] "time" \in names -> [value EXCEPT !.time = m.time[@]]
           [] {"up", "vars"} \subseteq names -> [value EXCEPT !.up = New(m.scope, @), !.vars = [name \in DOMAIN @ |-> Moved(m, @[name])]]
           [] OTHER -> [name \in names |-> Moved(m, value[name])]

MovedHook(m, hook) ==
    IF hook.on = "handler" THEN [hook EXCEPT !.handler = Moved(m, @)] ELSE
    [hook EXCEPT !.id = New(IF hook.on = "scope" THEN m.scope ELSE IF hook.on = "await" THEN m.promise ELSE m.operation, @)]

MovedCallback(m, callback) ==
    [field \in DOMAIN callback |->
        LET value == callback[field] IN
        CASE field \in {"promise", "start", "result"} -> New(m.promise, value)
          [] field = "scope" -> New(m.scope, value)
          [] field = "stub" -> m.object[value]
          [] field = "timer" -> New(m.operation, value)
          [] field = "hook" -> MovedHook(m, value)
          [] field = "group" -> New(m.group, value)
          [] field \in {"links", "promises"} -> [i \in DOMAIN value |-> m.promise[value[i]]]
          [] field \in {"success", "failure", "value", "carry", "reducer"} -> Moved(m, value)
          [] OTHER -> value]

MovedScope(m, scope) ==
    [scope EXCEPT !.parent = New(m.scope, @), !.up = New(m.scope, @), !.promise = m.promise[@], !.error = Moved(m, @), !.cancelReason = Moved(m, @),
                  !.vars = [name \in DOMAIN @ |-> Moved(m, @[name])], !.onCancel = [i \in DOMAIN @ |-> MovedHook(m, @[i])]]

MovedPromise(m, promise) ==
    [promise EXCEPT !.scope = New(m.scope, @), !.value = Moved(m, @), !.slots = Moved(m, @), !.then = [i \in DOMAIN @ |-> MovedCallback(m, @[i])]]

MovedObject(m, object) ==
    IF IsStub(object) THEN [object EXCEPT !.id = New(m.operation, @), !.execution = m.promise[@], !.result = New(m.promise, @)]
    ELSE [name \in DOMAIN object |-> Moved(m, object[name])]

MovedOperation(m, operation) ==
    CASE operation.kind = "childStart" -> [operation EXCEPT !.args = <<m.operation[@[1]]>>]
      [] operation.kind = "childSignal" /\ "child" \in DOMAIN operation -> [operation EXCEPT !.child = m.operation[@]]
      [] "overtakes" \in DOMAIN operation -> [operation EXCEPT !.overtakes = {m.operation[id] : id \in @}]
      [] OTHER -> operation

MovedEntry(m, entry) ==
    CASE entry.do = "start" -> entry
      [] entry.do = "resume" -> [entry EXCEPT !.target = m.scope[@], !.value = Moved(m, @)]
      [] entry.do = "settle" -> [entry EXCEPT !.target = m.promise[@], !.scope = New(m.scope, @), !.value = Moved(m, @)]

MovedCancellers(m, cancellers) ==
    LET kept == DOMAIN cancellers \cap DOMAIN m.promise
        old(p) == CHOOSE other \in kept : m.promise[other] = p
    IN [p \in {m.promise[other] : other \in kept} |->
           LET canceller == cancellers[old(p)] IN
           [canceller EXCEPT !.parent = New(m.promise, @), !.targets = [i \in DOMAIN @ |-> m.promise[@[i]]]]]

MovedEntries(m, entries) == [i \in DOMAIN entries |-> [entries[i] EXCEPT !.closure = Moved(m, @)]]

MovedHandler(m, entry) == [entry EXCEPT !.handlers = MovedEntries(m, @), !.validators = MovedEntries(m, @)]

MovedRegistry(m, registry) ==
    IF registry = <<>> THEN registry
    ELSE [registry EXCEPT !.signals = [name \in DOMAIN @ |-> MovedHandler(m, @[name])], !.updates = [name \in DOMAIN @ |-> MovedHandler(m, @[name])],
                          !.queries = [name \in DOMAIN @ |-> Moved(m, @[name])], !.dynamicSignal = MovedHandler(m, @),
                          !.dynamicUpdate = MovedHandler(m, @), !.dynamicQuery = Moved(m, @)]

WithMovedFields(m, s) ==
    [field \in DOMAIN s |->
        CASE field = "cancellers" -> MovedCancellers(m, s.cancellers)
          [] field = "abandoned" -> [s.abandoned EXCEPT !.scopes = {m.scope[c] : c \in @}]
          [] field = "registry" -> MovedRegistry(m, s.registry)
          [] OTHER -> s[field]]

RECURSIVE AsSequence(_)
AsSequence(names) == IF names = {} THEN <<>> ELSE LET name == CHOOSE name \in names : TRUE IN <<name>> \o AsSequence(names \ {name})

Clean(before, after) ==
    LET s == Trimmed(after)
        kept == Kept(s)
        operations == Ordered(Numbers(kept, "operation") \cap DOMAIN s.operations, s.nextId)
        scopes == Ordered(Numbers(kept, "scope"), Len(s.scopes))
        promises == Ordered(Numbers(kept, "promise"), Len(s.promises))
        objects == Ordered(Numbers(kept, "object"), Len(s.heap))
        m == [promise |-> Ranks(Numbers(kept, "promise")), scope |-> Ranks(Numbers(kept, "scope")), object |-> Ranks(Numbers(kept, "object")),
              operation |-> Ranks(Numbers(kept, "operation") \cap DOMAIN s.operations), time |-> Ranks(Numbers(kept, "time")),
              group |-> Ranks({s.awaits[i].group : i \in DOMAIN s.awaits})]
        size == Len(operations)
        ended == AsSequence({s.operations[id].name : id \in {id \in DOMAIN s.operations : id > before.nextId}} \cap Counted)
        fields == WithMovedFields(m, s)
        guesses == IF ~Choosing THEN fields
                   ELSE [fields EXCEPT !.choices = <<>>, !.remembered = IF Closed(s) THEN <<>> ELSE MovedAnswers(m, s)]
    IN [guesses EXCEPT !.heap = [i \in DOMAIN objects |-> MovedObject(m, @[objects[i]])],
                 !.scopes = [i \in DOMAIN scopes |-> MovedScope(m, @[scopes[i]])],
                 !.promises = [i \in DOMAIN promises |-> MovedPromise(m, @[promises[i]])],
                 !.loop = [layer \in DOMAIN @ |-> [i \in DOMAIN @[layer] |-> MovedEntry(m, @[layer][i])]],
                 !.requests = [i \in {i \in 1..size : operations[i] \in DOMAIN @} |-> m.promise[@[operations[i]]]],
                 !.awaits = [i \in DOMAIN @ |-> [group |-> m.group[@[i].group], closure |-> Moved(m, @[i].closure), promise |-> m.promise[@[i].promise]]],
                 !.groups = Cardinality(DOMAIN m.group),
                 !.operations = [i \in 1..(size + Len(ended)) |-> IF i <= size THEN MovedOperation(m, @[operations[i]])
                                                                  ELSE [kind |-> "", name |-> ended[i - size], status |-> "completed"]],
                 !.live = {m.operation[id] : id \in @},
                 !.nextId = size + Len(ended),
                 !.clock = Cardinality(DOMAIN m.time)]

Timed(s) == [clock |-> 0] @@ s

Fresh == Timed(Initial)

Recounted(s) ==
    [s EXCEPT !.scopes = [c \in DOMAIN @ |-> IF @[c].wait.next = "" THEN @[c]
                                              ELSE [@[c] EXCEPT !.vars = [name \in DOMAIN @ |-> IF name \in DOMAIN Counters THEN Counters[name] ELSE @[name]]]]]

Outcomes(s, events) == IF Choosing THEN Runs(s, events) ELSE <<Run(s, events)>>

Choices(s) == IF Choosing THEN s.choices ELSE <<>>

Unchosen(s) == IF Choosing THEN [s EXCEPT !.choices = <<>>] ELSE s

Answered(s, moves) ==
    LET events == SelectSeq(moves, LAMBDA event : event.event /= "choice")
        choices == SelectSeq(moves, LAMBDA event : event.event = "choice" /\ "reason" \notin DOMAIN event)
        tape == [i \in DOMAIN choices |-> choices[i].answer]
    IN IF Choosing THEN Tried(s, events, tape)[1] ELSE Run(s, events)

Renewed(s) == IF \E c \in DOMAIN s.scopes : Unfinished(s, s.scopes[c]) THEN s ELSE [s EXCEPT !.messages = 0]

NextNames(names, merged, after, nextId) ==
    LET operations == KeptOperations(after) IN
    [i \in DOMAIN operations |-> IF operations[i] > merged.nextId THEN operations[i] - merged.nextId + nextId ELSE names[operations[i]]]

RealEvents(names, events, messages) ==
    LET m == [operation |-> names] IN
    [i \in DOMAIN events |->
        LET event == events[i] IN
        CASE event.event = "reply" -> Reply(names[event.id], event.ok, Moved(m, ReplyValue(event)))
          [] event.event = "update" -> [event EXCEPT !.update = UpdateId(messages + Messages(SubSeq(events, 1, i)))]
          [] OTHER -> event]
====

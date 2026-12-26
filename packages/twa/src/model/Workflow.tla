---- MODULE Workflow ----
EXTENDS Integers, Sequences, TLC

CONSTANTS Steps, Tasks, Operations, Conditions, Closed, Largest, IsCertain

VARIABLES at, turn, cancelled, interrupted, open, seen, done, failed, touched, answers

operations == <<open, seen, done, failed>>
memory == <<touched, answers>>
vars == <<at, turn, cancelled, interrupted, operations, memory>>

Main == 1
Nobody == 0
NotStarted == 1
Many == 2

TaskIds == 1..Len(Tasks)
OperationIds == 1..Len(Operations)
Handlers == {t \in TaskIds : Tasks[t].handler}
Pauses == {"idle", "wait", "join", "until", "handlers", "end"}

Step(t) == Steps[at[t]]
IsActive(t) == Step(t).op \notin {"idle", "end"}
IsOver == Step(Main).op = "end"
HasEnded == turn = Nobody /\ IsOver

Init ==
    /\ \E entry \in Tasks[Main].entries : at = [t \in TaskIds |-> IF t = Main THEN entry ELSE NotStarted]
    /\ turn = Nobody
    /\ cancelled = {}
    /\ interrupted = {}
    /\ open = [k \in OperationIds |-> 0]
    /\ seen = [k \in OperationIds |-> FALSE]
    /\ done = [k \in OperationIds |-> FALSE]
    /\ failed = [k \in OperationIds |-> "no"]
    /\ touched = Closed
    /\ answers = [c \in 1..Conditions |-> 0]

Pausing(step) == step.op \in Pauses

RECURSIVE Caller(_)
Caller(t) ==
    LET parent == Tasks[t].parent
    IN  IF parent = Nobody \/ ~Pausing(Step(parent)) THEN parent ELSE Caller(parent)

TurnAfter(t, next) == IF Pausing(Steps[next]) THEN Caller(t) ELSE t

Go(t, targets) ==
    \E next \in targets :
        /\ at' = [at EXCEPT ![t] = next]
        /\ turn' = TurnAfter(t, next)

Forget(gone) ==
    /\ open' = [k \in OperationIds |-> IF k \in gone THEN 0 ELSE open[k]]
    /\ done' = [k \in OperationIds |-> k \notin gone /\ done[k]]
    /\ failed' = [k \in OperationIds |-> IF k \in gone THEN "no" ELSE failed[k]]

Interrupt(t) ==
    /\ Go(t, Step(t).raises.cancel)
    /\ interrupted' = interrupted \ {t}
    /\ UNCHANGED <<cancelled, operations, memory>>

Start(t) ==
    LET step == Step(t)
        k == step.operation
    IN  /\ Go(t, step.to)
        /\ IF k = 0
           THEN UNCHANGED operations
           ELSE /\ open' = [open EXCEPT ![k] = IF @ = 0 \/ seen[k] \/ ~Operations[k].counted THEN 1 ELSE Many]
                /\ seen' = [seen EXCEPT ![k] = FALSE]
                /\ done' = [done EXCEPT ![k] = @ /\ ~seen[k]]
                /\ failed' = [failed EXCEPT ![k] = IF seen[k] THEN "no" ELSE @]
        /\ UNCHANGED <<cancelled, interrupted, memory>>

StartIsRefused(t) ==
    /\ Go(t, Step(t).raises.cancel)
    /\ UNCHANGED <<cancelled, interrupted, operations, memory>>

Broken(step) == {k \in step.operations : failed[k] # "no"}
AllAreClosed(step) == \A k \in step.operations : open[k] = 0
OneIsDone(step) == \E k \in step.operations : done[k]

WaitIsOver(step) ==
    \/ AllAreClosed(step)
    \/ step.mode # "all" /\ OneIsDone(step)
    \/ step.mode # "any" /\ Broken(step) # {}

Wait(t) ==
    LET step == Step(t)
        broken == Broken(step)
        goes == broken = {} \/ (step.mode # "all" /\ OneIsDone(step))
        breaks == step.mode # "any" \/ ~OneIsDone(step)
        isEmpty == step.mode # "all" /\ broken = {} /\ ~OneIsDone(step)
    IN  /\ isEmpty => ~IsCertain
        /\ \/ goes /\ Go(t, step.to)
           \/ breaks /\ \E k \in broken : Go(t, step.raises[failed[k]])
           \/ isEmpty /\ step.mode = "any" /\ Go(t, step.raises.cancel)
        /\ Forget(step.operations \ step.again)
        /\ seen' = [k \in OperationIds |-> k \in step.again \/ (seen[k] /\ k \notin step.operations)]
        /\ UNCHANGED <<cancelled, interrupted, memory>>

Until(t) ==
    LET step == Step(t)
    IN  /\ step.timed \/ step.reads \cap touched = {}
        /\ Go(t, step.to)
        /\ touched' = touched \cup step.reads \cup step.sees
        /\ Forget(step.closes)
        /\ UNCHANGED <<cancelled, interrupted, seen, answers>>

Answered(step) == step.condition # 0 /\ answers[step.condition] # 0

Choose(t) ==
    LET step == Step(t)
    IN  /\ IF Answered(step)
           THEN Go(t, step.ways[answers[step.condition]]) /\ UNCHANGED memory
           ELSE /\ step.reads \cap touched = {}
                /\ touched' = touched \cup step.reads
                /\ \E way \in 1..Len(step.ways) :
                    /\ Go(t, step.ways[way])
                    /\ answers' = IF step.condition = 0 THEN answers ELSE [answers EXCEPT ![step.condition] = way]
        /\ UNCHANGED <<cancelled, interrupted, operations>>

Write(t) ==
    LET step == Step(t)
    IN  /\ Go(t, step.to)
        /\ touched' = (touched \ step.learns) \cup step.writes
        /\ answers' = [c \in 1..Conditions |-> IF c \in step.changes THEN 0 ELSE answers[c]]
        /\ UNCHANGED <<cancelled, interrupted, operations>>

Fork(t) ==
    LET step == Step(t)
        scope == step.task
    IN  /\ IF IsActive(scope) \/ (IsOver /\ t \in cancelled)
           THEN Go(t, step.to) /\ UNCHANGED cancelled
           ELSE \E next \in step.to, entry \in Tasks[scope].entries :
                    /\ at' = [at EXCEPT ![t] = next, ![scope] = entry]
                    /\ turn' = IF Pausing(Steps[entry]) THEN TurnAfter(t, next) ELSE scope
                    /\ cancelled' = cancelled \ {scope}
        /\ UNCHANGED <<interrupted, operations, memory>>

Look(t) ==
    LET step == Step(t)
    IN  /\ Go(t, IF step.task \in cancelled THEN step.raises.cancel ELSE step.to)
        /\ UNCHANGED <<cancelled, interrupted, operations, memory>>

Join(t) ==
    LET step == Step(t)
        scope == Step(step.task)
    IN  /\ Go(t, IF scope.op = "end" /\ scope.result # "completed" THEN step.raises[scope.result] ELSE step.to)
        /\ UNCHANGED <<cancelled, interrupted, operations, memory>>

Pass(t) ==
    /\ Go(t, Step(t).to)
    /\ UNCHANGED <<cancelled, interrupted, operations, memory>>

RECURSIVE BelongsTo(_, _)
BelongsTo(t, scope) ==
    \/ t = scope
    \/ ~Tasks[t].detached /\ IsActive(t) /\ BelongsTo(Tasks[t].parent, scope)

CancelWith(scope) ==
    LET hit == {t \in TaskIds : BelongsTo(t, scope)}
        lost == {k \in OperationIds : open[k] > 0 /\ \E t \in hit : k \in Tasks[t].operations}
    IN  /\ cancelled' = cancelled \cup hit
        /\ interrupted' = interrupted \cup {t \in hit : Step(t).op \in {"until", "handlers"}}
        /\ open' = [k \in OperationIds |-> IF k \in lost THEN 0 ELSE open[k]]
        /\ failed' = [k \in OperationIds |-> IF k \in lost /\ Operations[k].outcomes # {} THEN "cancel" ELSE failed[k]]
        /\ UNCHANGED <<seen, done, memory>>

CancelScope(t) == Go(t, Step(t).to) /\ CancelWith(Step(t).task)

Finish(t) ==
    LET step == Step(t)
    IN  /\ \E next \in step.to : at' = [at EXCEPT ![t] = next, ![Main] = step.end]
        /\ turn' = Nobody
        /\ UNCHANGED <<cancelled, interrupted, operations, memory>>

MustRun(t) ==
    LET step == Step(t)
    IN  CASE step.op \in {"idle", "end"} -> FALSE
          [] step.op = "until" -> t \in interrupted
          [] step.op = "handlers" -> t \in interrupted \/ \A h \in Handlers : ~IsActive(h)
          [] step.op = "wait" -> WaitIsOver(step)
          [] step.op = "join" -> ~IsActive(step.task)
          [] OTHER -> TRUE

CanRun(t) ==
    CASE turn # Nobody -> turn = t
      [] MustRun(t) -> ~IsOver \/ t \in cancelled
      [] OTHER -> ~IsOver /\ Step(t).op = "until"

Run(t) ==
    /\ CanRun(t)
    /\ LET op == Step(t).op
       IN  CASE t \in interrupted -> Interrupt(t)
             [] op = "start" -> IF t \in cancelled THEN StartIsRefused(t) ELSE Start(t)
             [] op = "wait" -> Wait(t)
             [] op = "until" -> Until(t)
             [] op = "choose" -> Choose(t)
             [] op = "write" -> Write(t)
             [] op = "fork" -> Fork(t)
             [] op = "look" -> Look(t)
             [] op = "join" -> Join(t)
             [] op = "handlers" -> Pass(t)
             [] op = "cancel" -> CancelScope(t)
             [] op = "finish" -> Finish(t)

IsQuiet == ~IsOver /\ turn = Nobody /\ \A t \in TaskIds : ~MustRun(t)

Answer(k) ==
    /\ open[k] > 0
    /\ Operations[k].outcomes # {}
    /\ IsQuiet
    /\ \E left \in (IF open[k] = Many THEN {1, Many} ELSE {0}) : open' = [open EXCEPT ![k] = left]
    /\ \E outcome \in Operations[k].outcomes :
        /\ done' = [done EXCEPT ![k] = @ \/ outcome = "done"]
        /\ failed' = [failed EXCEPT ![k] = IF @ = "no" /\ outcome \notin {"ok", "done"} THEN outcome ELSE @]
    /\ UNCHANGED <<at, turn, cancelled, interrupted, seen, memory>>

Message(h) ==
    /\ at[h] = NotStarted
    /\ at[Tasks[h].before] # NotStarted
    /\ IsQuiet
    /\ Go(h, Tasks[h].entries)
    /\ UNCHANGED <<cancelled, interrupted, operations, memory>>

Cancel ==
    /\ Main \notin cancelled
    /\ IsQuiet
    /\ CancelWith(Main)
    /\ UNCHANGED <<at, turn>>

Next ==
    \/ \E t \in TaskIds : Run(t)
    \/ \E k \in OperationIds : Answer(k)
    \/ \E h \in Handlers : Message(h)
    \/ Cancel

Spec == Init /\ [][Next]_vars

RECURSIVE IsWanted(_)
IsWanted(t) ==
    \/ ~Tasks[t].reaction
    \/ \E u \in TaskIds : Step(u).op = "join" /\ Step(u).task = t /\ IsWanted(u)

IsAwaited(k) == \E t \in TaskIds : Step(t).op = "wait" /\ k \in Step(t).operations /\ IsWanted(t)

NoOperationIsLost ==
    HasEnded /\ Step(Main).result = "completed" =>
        \A k \in OperationIds : Operations[k].matters /\ open[k] > 0 => seen[k] \/ IsAwaited(k)

RECURSIVE CanBeOver(_)
CanBeOver(t) ==
    LET step == Step(t)
    IN  \/ step.op = "until" /\ step.over
        \/ step.op = "join" /\ step.over /\ CanBeOver(step.task)

NoHandlerRuns ==
    HasEnded /\ Step(Main).result # "cancel" =>
        \A h \in Handlers : Tasks[h].abandoned \/ ~IsActive(h) \/ CanBeOver(h)

EachCleanupStarts ==
    turn \in cancelled => Step(turn).op # "start" \/ ~Step(turn).cleans

IsSmall == TLCGet("distinct") <= Largest
====

# Removal of finished records

## The list of a layer

A layer gives data (`runtime/server.rs`, `runtime/scheduler.rs`, `runtime/value.rs`) and small TLA+ operators (`runtime/*List.tla`) beside its runtime. The pass (`pass/*.rs`) makes the module `Reduction.tla` from them. The pass names no field, no kind of record, no PHP and no Temporal.

| Part | Content | Example |
|---|---|---|
| `tables` | a sort and the state fields that hold its records. Many layers can add a field to one sort | `operation`: `operations` (server), `requests` (scheduler) |
| `forms` | where a value has a pointer: `To(sort)`, `Each`, `Members`, `Fields`, `By(tag, cases)`, `Named`, `Last(sort)`, `Exact`, `Value` and `Tagged` (a value that tells its own type) | a hook: `By("on", scope: id To scope, request: id To operation)` |
| `roots` | the records that act without a pointer to them | scope 1, a handler that did not finish |
| `beside` | the pointers that no field has | a Nexus operation and its start, `id` and `id + 1` |
| `Settled(s)` | the rule for "finished": the fields that nobody reads after the end | an answered operation has no timer order |

A kind of record without a case in `By` stops the check with an error. It does not give a wrong answer.

A check names the records of the past that it reads (`Check::reads`, `checks/Facts.tla`): an open operation and an open handler at the end, a start in this task.

The pass: `Settled`, then the closure of the pointers from the roots, then new numbers in the old order in each table and in each pointer. The model always calls `Reduction!Small`. In the full graph the file `Reduction.tla` gives the state back.

## Why the answers are the same

Let `c(s)` be the reduced state and `r` the map from old to new numbers. The claim is that `c` is a functional bisimulation:

1. `Batches(c(s)) = r(Batches(s))`.
2. For each batch `b`: `c(Run(s, b)) = c(Run(c(s), r(b)))`, choice by choice, with equal commands after the map.
3. Each fact that a check reads has the same value in `s` and in `c(s)`.

Reason: the closure has each record that the runtime can read. The runtime compares numbers only for equality and order, and `r` keeps both. `tests/worlds/Square.tla` states 1, 2 and 3 as invariants of the full graph, so everystate proves them for a model. After a change of a list or of the runtime, run it for the workflows of a project:

    PROJECT=<folder> cargo test -p twa -- --ignored workflows_of_a_project --nocapture

It stops in each model after 60 CPU seconds.

**Safety** follows from 1 to 3. **Liveness** needs two more conditions:

- A delivery must be visible to the fairness. The index is `<<state, batch, turn>>`, and `turn` changes only if a delivery gives the same `state` and `batch`. In the search for an endless run `batch` keeps only the kinds of the events (`Told <- Kinds`), because the fairness reads nothing else. With the full events each pair of a state and a delivery is a node of its own.
- `Cut` counts operations of the past. In a reduced graph it counts the kept records, so a loop that closes is a cycle and not a cut. A loop that does not close has no bound, thus the search of the reduced graph has a limit of states.

## When the pass is off

The pass costs approximately 110 microseconds for each generated state, a step costs 15 to 25. The search starts without the pass. At 3,000 states a second search with the pass starts beside it. The first search that decides gives the answer. A cut and a limit are not decisions. Each of the two searches has one half of the seconds and of the memory of the check.

## What the pass needs from the runtime

- A number that a workflow can put into a text does not change. A workflow can cut, join and count a text, so the pass cannot find the number there again. Thus the token of a Nexus operation has the number of the start (`tokens` in the state) and not the number of the operation. All tokens are equal if the workflow reads no token (`Details`). If it reads a token, the number grows, so an endless loop that starts Nexus operations does not close. Add a rule when a real workflow shows this.
- The time of a task is one more than the last kept time (`Last("time")`).
- The pass removes `slots` of a settled promise. If a linked promise needs a list of its origins again, give the list a field of its own.
- `remembered` has promise numbers in its keys. The export does not write it now. Before the export writes it, give it a form in the list of the scheduler.
- With `cancellers` in the state, a callback to a settled promise stays, because `cancel` reads it. A loop that races against one lasting promise does not close there and gets to the limit of states. Add a rule when a real workflow shows this.

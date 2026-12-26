use super::given::{Case, check_steps};

#[test]
fn a_wait_for_all_ends_each_operation_of_the_list() {
    check_steps(&[
        Case {
            code: "yield Promise::all([$this->checks->inspect(), $this->checks->note()]);",
            answer: "green",
        },
        Case {
            code: "$a = $this->checks->inspect(); $b = $this->checks->note(); yield Promise::all([$a]);",
            answer: "lost",
        },
        Case {
            code: "$jobs = []; $jobs[] = $this->checks->inspect(); $jobs[] = $this->checks->note(); yield Promise::all($jobs);",
            answer: "green",
        },
        Case {
            code: "$jobs = []; foreach ([1, 2] as $n) { $jobs[$n] = $this->checks->inspect(); } yield Promise::all($jobs);",
            answer: "green",
        },
        Case {
            code: "$jobs = array_map(fn($n) => $this->checks->inspect(), [1, 2]); yield Promise::all($jobs);",
            answer: "green",
        },
        Case {
            code: "yield Promise::map([$this->checks->inspect()], fn($x) => $x);",
            answer: "green",
        },
        Case {
            code: "yield Promise::reduce([$this->checks->inspect()], fn($sum, $x) => $sum);",
            answer: "green",
        },
        Case {
            code: "$jobs = [$this->checks->inspect(), $this->checks->note()]; foreach ($jobs as $job) { yield $job; }",
            answer: "green",
        },
    ]);
}

#[test]
fn a_wait_for_one_does_not_lose_the_others() {
    check_steps(&[
        Case {
            code: "yield Promise::any([$this->checks->inspect(), $this->checks->note()]);",
            answer: "green",
        },
        Case {
            code: "yield Promise::race([$this->checks->inspect(), Workflow::timer(5)]);",
            answer: "green",
        },
        Case {
            code: "yield Promise::any([$this->checks->inspect()]); $this->checks->note();",
            answer: "lost",
        },
        Case {
            code: "yield Promise::some([$this->checks->inspect(), $this->checks->note()], 1);",
            answer: "maybe lost, Promise::some waits for a part of its promises",
        },
    ]);
}

#[test]
fn a_reaction_belongs_to_its_promise() {
    check_steps(&[
        Case {
            code: "yield $this->checks->inspect()->then(fn($x) => $x);",
            answer: "green",
        },
        Case {
            code: "yield $this->checks->inspect()->then(fn($x) => $this->checks->note());",
            answer: "green",
        },
        Case {
            code: "yield $this->checks->inspect()->catch(fn(\\Throwable $e) => $this->checks->close());",
            answer: "cleanup",
        },
        Case {
            code: "yield $this->checks->inspect()->catch(fn(\\Throwable $e) => null);",
            answer: "green",
        },
        Case {
            code: "yield $this->checks->inspect()->finally(fn() => $this->checks->close());",
            answer: "cleanup",
        },
    ]);
}

#[test]
fn a_reaction_runs_after_the_operation() {
    check_steps(&[
        Case {
            code: "$this->checks->inspect()->then(function () { $this->answer = 'yes'; }); yield Workflow::await(fn() => $this->answer !== null);",
            answer: "maybe lost",
        },
        Case {
            code: "$this->checks->inspect()->then(function () { $this->answer = 'yes'; }); yield Workflow::timer(5);",
            answer: "lost",
        },
        Case {
            code: "yield $this->checks->inspect()->then(function () { $this->answer = 'yes'; });",
            answer: "green",
        },
        Case {
            code: "$this->checks->inspect()->then(fn() => $this->checks->note()); yield Workflow::timer(5);",
            answer: "lost",
        },
    ]);
}

#[test]
fn a_name_waits_for_each_operation_that_the_code_puts_into_it() {
    check_steps(&[
        Case {
            code: "$job = $this->checks->inspect(); if ($this->running) { $job = $this->checks->note(); } yield $job;",
            answer: "green",
        },
        Case {
            code: "$this->jobs[] = $this->checks->inspect(); yield Promise::all($this->jobs);",
            answer: "green",
        },
        Case {
            code: "$this->jobs[] = $this->checks->inspect(); yield Promise::all($this->answers);",
            answer: "maybe lost, the code gives no value to this name",
        },
        Case {
            code: "return $this->checks->inspect();",
            answer: "green",
        },
    ]);
}

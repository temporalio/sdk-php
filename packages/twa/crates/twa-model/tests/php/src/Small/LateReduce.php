<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateReduce
{
    private int $round = 0;

    #[WorkflowMethod]
    public function run()
    {
        while ($this->round < 2) {
            $this->round++;
            $sum = yield Workflow::async(function () {
                if ($this->round === 1) {
                    $first = new Box(1);
                    yield Workflow::timer($first->size);

                    return 0;
                }
                $factor = new Box(3);

                return yield Promise::reduce(
                    [Workflow::timer(2)->then(static fn() => 1), Workflow::timer(3)->then(static fn() => 2)],
                    static fn(int $carry, int $value): int => $carry + $value * $factor->size,
                    0,
                );
            });
        }

        return $sum;
    }
}

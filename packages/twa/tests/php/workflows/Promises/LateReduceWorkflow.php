<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateReduceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::async(static function () {
            yield Workflow::timer(1);
        });

        return yield Workflow::async(static function () {
            $count = 0;
            $sum = yield Promise::reduce(
                [Workflow::timer(2)->then(static fn() => 1), Workflow::timer(3)->then(static fn() => 2)],
                static function (int $carry, int $value) use (&$count): int {
                    $count++;

                    return $carry + $value * $count;
                },
                0,
            );

            return [$sum, $count];
        });
    }
}

<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReduceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            return yield Promise::reduce(
                ['a' => Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 'plain' => 5, 'b' => Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')],
                static fn(int $carry, int $value, int $index, int $total): int => $carry * 10 + $value + $index * 100 + $total * 1000,
                1,
            );
        } catch (\Throwable $e) {
            return $e instanceof ActivityFailure;
        }
    }
}

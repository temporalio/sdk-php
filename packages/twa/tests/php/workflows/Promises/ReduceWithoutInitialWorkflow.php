<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReduceWithoutInitialWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sum = static fn(?int $carry, int $value): int => ($carry ?? 0) + $value;

        return [
            yield Promise::reduce([Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')], $sum),
            yield Promise::reduce([], $sum),
            yield Promise::reduce([1, 2], $sum, Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')),
        ];
    }
}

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
final class MapWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            return yield Promise::map(
                ['a' => Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 7 => Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'), 'plain' => 3],
                static fn(int $value): int => $value * 10,
            );
        } catch (\Throwable $e) {
            return $e instanceof ActivityFailure;
        }
    }
}

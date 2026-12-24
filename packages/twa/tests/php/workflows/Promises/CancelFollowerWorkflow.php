<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelFollowerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $scope = Workflow::async(static function () {
            try {
                yield Workflow::timer(5);
            } catch (CanceledFailure) {
                yield Workflow::asyncDetached(static fn() => yield Workflow::timer(7));
            }

            return 1;
        });
        $combined = Promise::all([$scope]);
        $first = $combined->then(static fn(array $values): int => 1);
        $second = $combined->then(static fn(array $values): int => 2);
        $first->cancel();
        $first->cancel();
        $before = $scope->isCancelled();
        $second->cancel();

        return [$before, $scope->isCancelled(), yield $first, yield $second];
    }
}

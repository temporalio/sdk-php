<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelSettledWorkflow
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
        $race = Promise::race([1, $scope]);
        $race->cancel();
        $scopeCallback = $scope->then(static fn(int $value): int => $value);
        $scopeCallback->cancel();

        return [yield $race, $scope->isCancelled(), yield $scopeCallback];
    }
}

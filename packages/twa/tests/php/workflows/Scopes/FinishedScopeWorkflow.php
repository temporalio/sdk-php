<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FinishedScopeWorkflow
{
    private int $calls = 0;

    #[WorkflowMethod]
    public function run()
    {
        $scope = Workflow::async(static function () {
            yield Workflow::timer(1);

            return 'value';
        });
        $scope->onCancel(function () {
            ++$this->calls;
        });
        $first = yield $scope;
        $scope->cancel();
        try {
            $second = yield $scope;
        } catch (CanceledFailure $e) {
            $second = 'cancelled';
        }

        return [$first, $second, $scope->isCancelled(), $this->calls];
    }
}

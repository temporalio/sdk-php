<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SelfCancelWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $scope = null;
        $scope = Workflow::async(static function () use (&$scope) {
            yield Workflow::timer(1);
            $scope->cancel();
            try {
                yield Workflow::timer(2);
            } catch (CanceledFailure $e) {
                return 'inside';
            }
        });
        try {
            return yield $scope;
        } catch (CanceledFailure $e) {
            return 'outside';
        }
    }
}

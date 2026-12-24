<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DetachedScopeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $scope = Workflow::asyncDetached(static function () {
            yield Workflow::timer(5);

            return 'finished';
        });
        $scope->cancel();

        return [$scope->isDetached(), $scope->isCancelled(), yield $scope];
    }
}

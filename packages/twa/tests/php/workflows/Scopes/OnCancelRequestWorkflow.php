<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OnCancelRequestWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $scope = Workflow::async(static function () {
            yield Workflow::timer(5);

            return 1;
        });
        $scope->onCancel(static fn() => Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
        yield Workflow::timer(1);
        $scope->cancel();
    }
}

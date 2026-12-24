<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OnCancelCleanupWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $scope = Workflow::async(static fn() => yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
        $scope->onCancel(static function () {
            Workflow::asyncDetached(static fn() => yield Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
        });
        yield Workflow::timer(1);
        $scope->cancel();
        try {
            return yield $scope;
        } catch (CanceledFailure) {
            yield Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

            return 'cancelled';
        }
    }
}

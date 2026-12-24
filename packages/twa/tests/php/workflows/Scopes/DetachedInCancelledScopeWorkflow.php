<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DetachedInCancelledScopeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $scope = Workflow::async(static function () {
            try {
                yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
            } catch (CanceledFailure | ActivityFailure $e) {
                $cleanup = Workflow::asyncDetached(static function () {
                    yield Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

                    return 'cleaned';
                });
                try {
                    yield Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
                } catch (CanceledFailure) {
                    return yield $cleanup;
                }
            }

            return 'done';
        });
        yield Workflow::timer(1);
        $scope->cancel();
        $scope->then(static fn(string $value): string => $value);

        return yield Workflow::awaitWithTimeout(9, static fn(): bool => false);
    }
}

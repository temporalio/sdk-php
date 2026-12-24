<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OriginalMessageWorkflow
{
    #[WorkflowMethod('OriginalMessage')]
    public function run(string $mode)
    {
        if ($mode === 'created') {
            $failure = new ApplicationFailure('made here', 'Made', true);

            return $failure->getOriginalMessage();
        }
        try {
            if ($mode === 'child') {
                yield Workflow::newUntypedChildWorkflowStub('Child')->execute([], 'string');
            } elseif ($mode === 'canceled') {
                $scope = Workflow::async(fn () => yield Workflow::timer(10));
                $scope->cancel();
                yield $scope;
            } else {
                yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)), 'string');
            }
        } catch (CanceledFailure $failure) {
            return $failure->getOriginalMessage();
        } catch (TemporalFailure $failure) {
            return [$failure->getOriginalMessage(), $failure->getPrevious()->getOriginalMessage(), $failure->getPrevious()->getType(), $failure->getPrevious()->isNonRetryable()];
        }

        return 'done';
    }
}

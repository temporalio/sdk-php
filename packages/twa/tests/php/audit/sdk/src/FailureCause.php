<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailureCause
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            yield $activities->execute('charge');
        } catch (ActivityFailure $failure) {
            $cause = $failure->getPrevious();
            if ($cause instanceof ApplicationFailure && $cause->getType() === 'Declined') {
                yield $activities->execute('refuse');
            }

            return $failure->getActivityType();
        }

        return 'done';
    }
}

<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AskingFailure
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(10)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1));
        try {
            yield Workflow::executeActivity('alpha', [1], $options, 'int');
        } catch (ActivityFailure $failure) {
            if ($failure->getPrevious() instanceof TimeoutFailure) {
                yield Workflow::timer(1);
            }
            yield Workflow::timer(2);
        }
    }
}

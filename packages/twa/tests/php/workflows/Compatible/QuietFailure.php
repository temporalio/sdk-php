<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QuietFailure
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(10)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1));
        try {
            yield Workflow::executeActivity('alpha', [1], $options, 'int');
        } catch (ActivityFailure) {
            yield Workflow::timer(2);
        }
    }
}

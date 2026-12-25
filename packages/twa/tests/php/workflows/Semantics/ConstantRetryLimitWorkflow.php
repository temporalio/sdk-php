<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const LIMIT = 1 + 0;

#[WorkflowInterface]
final class ConstantRetryLimitWorkflow
{
    #[WorkflowMethod('ConstantRetryLimit')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(LIMIT));

        return yield Workflow::executeActivity('pay', [], $options, 'string');
    }
}

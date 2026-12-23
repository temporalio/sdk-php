<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownRetryLimitWorkflow
{
    private int $limit = 1;

    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts($this->limit));

        return yield Workflow::executeActivity('pay', [], $options, 'string');
    }
}

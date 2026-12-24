<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalActivityOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $options = LocalActivityOptions::new()
            ->withScheduleToCloseTimeout(5)
            ->withStartToCloseTimeout(5)
            ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
            ->withSummary('summary');

        return yield Workflow::executeActivity('a', [], $options, 'int');
    }
}

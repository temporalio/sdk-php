<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\Priority;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityOptionsWorkflow
{
    private const TIMEOUT = 5;

    private const ATTEMPTS = 2;

    private const CANCELLATION = ActivityCancellationType::WAIT_CANCELLATION_COMPLETED;

    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()
            ->withTaskQueue('queue')
            ->withScheduleToCloseTimeout(self::TIMEOUT)
            ->withScheduleToStartTimeout(new \DateInterval('PT5S'))
            ->withStartToCloseTimeout('5 seconds')
            ->withHeartbeatTimeout(5.5)
            ->withCancellationType(self::CANCELLATION)
            ->withRetryOptions(
                RetryOptions::new()
                    ->withInitialInterval(1)
                    ->withBackoffCoefficient(2.0)
                    ->withMaximumInterval(5)
                    ->withMaximumAttempts(self::ATTEMPTS)
                    ->withNonRetryableExceptions([\LogicException::class]),
            )
            ->withPriority(Priority::new(1)->withPriorityKey(2)->withFairnessKey('tenant')->withFairnessWeight(1.5))
            ->withSummary('summary');

        return yield Workflow::executeActivity('a', [], $options, 'int');
    }
}

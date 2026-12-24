<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityMessageWorkflow
{
    #[WorkflowMethod]
    public function run(bool $store)
    {
        try {
            yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)), 'string');
        } catch (\Throwable $e) {
            if ($store) {
                $message = $e->getPrevious()->getMessage();

                return $message;
            }

            return $e->getPrevious()->getMessage();
        }

        return 'done';
    }
}

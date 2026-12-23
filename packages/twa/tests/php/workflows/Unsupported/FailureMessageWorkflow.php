<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailureMessageWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withStartToCloseTimeout(1), 'void');
        } catch (ActivityFailure $e) {
            if ($e->getMessage() === 'declined') {
                return 'declined';
            }
        }

        return 'paid';
    }
}

<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentNegatedWorkflow
{
    #[WorkflowMethod('AbsentNegated')]
    public function run()
    {
        try {
            yield Workflow::executeActivity('charge', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string');
        } catch (ActivityFailure $failure) {
            return AbsentClassText::negated($failure);
        }

        return 'paid';
    }
}

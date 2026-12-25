<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailureCauseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::executeActivity('load', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        } catch (ActivityFailure $failure) {
            return $this->facts($failure);
        }
    }

    private function facts(ActivityFailure $failure): array
    {
        $cause = $failure->getPrevious();

        return $cause instanceof ApplicationFailure ? [$cause->getOriginalMessage(), $cause->getType(), $cause->isNonRetryable()] : [];
    }
}

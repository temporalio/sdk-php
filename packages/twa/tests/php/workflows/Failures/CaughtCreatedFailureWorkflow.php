<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CaughtCreatedFailureWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            $this->decline();
        } catch (ApplicationFailure $error) {
            return $error->getOriginalMessage() === 'no' && $error->getType() === 'Declined' && !$error->isNonRetryable() ? 'exact' : 'other';
        }
    }

    private function decline(): void
    {
        throw new ApplicationFailure('no', 'Declined', false);
    }
}

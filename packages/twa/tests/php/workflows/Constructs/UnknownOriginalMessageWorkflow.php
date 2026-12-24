<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownOriginalMessageWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            return yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        } catch (TemporalFailure $error) {
            $cause = $error->getPrevious();
            $message = $cause instanceof TemporalFailure ? $cause->getOriginalMessage() : $error->getMessage();
            $type = $cause instanceof ApplicationFailure ? $cause->getType() : 'none';
            $isFinal = $cause instanceof ApplicationFailure ? $cause->isNonRetryable() : false;

            return ['message' => $message, 'type' => $type, 'isFinal' => $isFinal];
        }
    }
}

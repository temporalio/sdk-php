<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationErrorCategory;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CreatedFailureWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $failure = new ApplicationFailure('no', 'Declined', true, EncodedValues::fromValues(['d']), new \LogicException('below'), new \DateInterval('PT5S'), ApplicationErrorCategory::Benign);
        if ($failure->getType() !== 'Declined' || !$failure->isNonRetryable() || $failure->getOriginalMessage() !== 'no') {
            return 'wrong';
        }

        throw $failure;
    }
}

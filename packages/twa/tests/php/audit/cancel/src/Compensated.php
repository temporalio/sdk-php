<?php

declare(strict_types=1);

namespace Example\Cancel;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Compensated
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::timer(10);
        } catch (CanceledFailure) {
            yield Workflow::executeActivity('compensate', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }

        return 1;
    }
}

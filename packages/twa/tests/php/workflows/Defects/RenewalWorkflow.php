<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RenewalWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(10);
        try {
            while (true) {
                yield Workflow::timer(30);
                yield Workflow::executeActivity('charge', [], $options, 'void');
            }
        } catch (CanceledFailure) {
            yield Workflow::executeActivity('refund', [], $options, 'void');
        }
    }
}

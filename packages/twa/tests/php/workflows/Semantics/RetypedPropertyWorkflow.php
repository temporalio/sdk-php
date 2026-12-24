<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RetypedPropertyWorkflow
{
    private mixed $last = 'none';

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withStartToCloseTimeout(1), 'void');
        } catch (ActivityFailure $error) {
            $this->last = $error;
            yield Workflow::timer(1);
        }
    }
}

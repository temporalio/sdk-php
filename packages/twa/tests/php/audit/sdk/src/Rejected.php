<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Rejected
{
    #[WorkflowMethod]
    public function run()
    {
        throw new ApplicationFailure('no', 'Declined', true);
    }
}

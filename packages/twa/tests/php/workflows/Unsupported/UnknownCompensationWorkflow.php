<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownCompensationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $saga = new Workflow\Saga();
        $saga->addCompensation(fn() => Workflow::getInfo()->searchAttributes['refund']);

        yield $saga->compensate();
    }
}

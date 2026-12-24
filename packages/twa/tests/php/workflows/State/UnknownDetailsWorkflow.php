<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownDetailsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::setCurrentDetails(Workflow::getInfo()->taskQueue);
        yield Workflow::timer(1);

        return Workflow::getCurrentDetails();
    }
}

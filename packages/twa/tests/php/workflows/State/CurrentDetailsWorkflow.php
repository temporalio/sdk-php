<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CurrentDetailsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = Workflow::getCurrentDetails();
        Workflow::setCurrentDetails('step 1');
        yield Workflow::timer(1);
        $second = Workflow::getCurrentDetails();
        Workflow::setCurrentDetails(null);

        return [$first, $second, Workflow::getCurrentDetails() ?? 'none'];
    }
}

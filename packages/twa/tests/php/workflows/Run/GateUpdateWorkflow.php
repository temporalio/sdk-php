<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GateUpdateWorkflow
{
    private bool $go = false;

    #[UpdateMethod]
    public function go(): void
    {
        $this->go = true;
    }

    #[WorkflowMethod('GateUpdate')]
    public function run()
    {
        yield Workflow::getVersion('gate', Workflow::DEFAULT_VERSION, 1);
        if ($this->go) {
            yield Workflow::executeActivity('job', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

            return 1;
        }
        yield Workflow::timer(1);

        return 2;
    }
}

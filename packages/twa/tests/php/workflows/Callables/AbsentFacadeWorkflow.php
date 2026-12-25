<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentFacadeWorkflow
{
    private $call;

    #[WorkflowMethod]
    public function run()
    {
        $this->call = [Workflow::class, 'absent'];

        return yield ($this->call)(1);
    }
}

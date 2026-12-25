<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentFunctionWorkflow
{
    private $call;

    #[WorkflowMethod]
    public function run()
    {
        $this->call = 'absent';

        return ($this->call)(1);
    }
}

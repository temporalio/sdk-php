<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentMethodWorkflow
{
    private $call;

    #[WorkflowMethod]
    public function run()
    {
        $this->call = [self::class, 'absent'];

        return ($this->call)(1);
    }
}

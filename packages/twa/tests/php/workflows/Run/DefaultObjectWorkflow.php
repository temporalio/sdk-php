<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DefaultObjectWorkflow
{
    #[WorkflowMethod('DefaultObject')]
    public function run()
    {
        $holder = new DefaultObjectHolder();
        $holder->counter->count++;

        return $holder->counter->count;
    }
}

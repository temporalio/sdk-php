<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReflectedArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $reflection = new \ReflectionProperty(Counter::class, 'count');
        $reflection->setValue($this, 1);
    }
}

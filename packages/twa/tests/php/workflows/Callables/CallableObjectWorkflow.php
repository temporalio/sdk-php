<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallableObjectWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new Doubler(new Negation()))->apply(1);
    }
}

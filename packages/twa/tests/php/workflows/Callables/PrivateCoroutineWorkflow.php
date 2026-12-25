<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PrivateCoroutineWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::async([$this, 'hidden']);
    }

    private function hidden(): \Generator
    {
        yield Workflow::timer(1);
    }
}

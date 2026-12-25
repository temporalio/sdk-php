<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PrivateCallbackWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1)->then([$this, 'hidden']);
    }

    private function hidden(): int
    {
        return 1;
    }
}

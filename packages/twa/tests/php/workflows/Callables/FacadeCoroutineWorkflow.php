<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FacadeCoroutineWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $call = [Workflow::class, 'uuid'];

        return yield Workflow::async($call);
    }
}

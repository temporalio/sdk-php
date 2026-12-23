<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvokableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield (new Delay(3))();
    }
}

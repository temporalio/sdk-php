<?php

declare(strict_types=1);

namespace App\Kinds;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
enum EnumWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return 1;
    }
}

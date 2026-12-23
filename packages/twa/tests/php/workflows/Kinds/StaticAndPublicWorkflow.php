<?php

declare(strict_types=1);

namespace App\Kinds;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticAndPublicWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return 1;
    }

    #[WorkflowMethod]
    public static function other()
    {
        return 2;
    }
}

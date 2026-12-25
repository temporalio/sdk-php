<?php

declare(strict_types=1);

namespace App\Loading;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MisplacedWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return 1;
    }
}

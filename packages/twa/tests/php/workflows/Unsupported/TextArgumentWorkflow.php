<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TextArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return \trim(5);
    }
}

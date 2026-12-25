<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SpinWorkflow
{
    #[WorkflowMethod('Spin')]
    public function run()
    {
        while (true) {
        }
    }
}

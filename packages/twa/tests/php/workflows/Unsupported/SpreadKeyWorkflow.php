<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SpreadKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $base = [1, 2];

        return [...$base, 5 => 'x'];
    }
}

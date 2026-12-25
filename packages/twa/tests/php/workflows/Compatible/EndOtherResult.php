<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EndOtherResult
{
    #[WorkflowMethod('Flow')]
    public function run()
    {
        return 4;
    }
}

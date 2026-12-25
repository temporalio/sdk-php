<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

function strtolower(string $text): string
{
    Workflow::timer(1);

    return 'custom';
}

#[WorkflowInterface]
final class ShadowedFunctionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return strtolower('X');
    }
}

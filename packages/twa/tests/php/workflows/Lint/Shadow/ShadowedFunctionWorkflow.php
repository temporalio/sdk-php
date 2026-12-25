<?php

declare(strict_types=1);

namespace App\Lint\Shadow;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

function time(): int
{
    return 1700000000;
}

#[WorkflowInterface]
final class ShadowedFunctionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return time();
    }
}

<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicObjectWorkflow
{
    #[WorkflowMethod]
    public function run(string $key): array
    {
        return [$key => new Basket('Ann', []), 'count' => 2];
    }
}

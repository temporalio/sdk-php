<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SpaceshipWorkflow
{
    #[WorkflowMethod('Spaceship')]
    public function run(int $left, ?int $right)
    {
        return [$left <=> 1, $left <=> 5, 2 <=> $left, $right <=> $left, $left <=> $right];
    }
}

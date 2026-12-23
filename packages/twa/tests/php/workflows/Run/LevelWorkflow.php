<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LevelWorkflow
{
    #[WorkflowMethod('Level')]
    public function run(Level $level, Level $limit = Level::Low)
    {
        return [$level === Level::High, $limit === Level::Low];
    }
}

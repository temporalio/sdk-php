<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ProjectClockWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [self::now(), ProjectClockWorkflow::random()];
    }

    private static function now(): int
    {
        return 0;
    }

    private static function random(): int
    {
        return rand();
    }
}

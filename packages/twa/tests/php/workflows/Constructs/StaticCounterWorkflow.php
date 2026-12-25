<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticCounterWorkflow
{
    private static int $count = 0;

    #[WorkflowMethod('StaticCounter')]
    public function run(): int
    {
        $before = self::$count;

        ++self::$count;

        return $before;
    }
}

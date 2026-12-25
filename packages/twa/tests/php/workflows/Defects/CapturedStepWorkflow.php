<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CapturedStepWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $value = 1;
        $pair = static fn(int $given): array => [$given, $value];

        return [$pair(\intdiv(4, 2)), (static fn(int $given): array => [$given, $value])(++$value), $value];
    }
}

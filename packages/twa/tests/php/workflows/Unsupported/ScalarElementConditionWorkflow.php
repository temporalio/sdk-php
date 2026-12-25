<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ScalarElementConditionWorkflow
{
    #[WorkflowMethod]
    public function run(mixed $size)
    {
        yield Workflow::await(static function () use ($size): bool {
            $size[0] = 1;

            return true;
        });

        return $size;
    }
}

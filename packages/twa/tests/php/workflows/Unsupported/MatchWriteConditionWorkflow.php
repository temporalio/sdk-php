<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MatchWriteConditionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(static function (): bool {
            $count = 1;
            $kind = match ($count) {
                2 => $count = 4,
                default => 0,
            };

            return $count === 1;
        });

        return $this->size;
    }

    private int $size = 0;
}

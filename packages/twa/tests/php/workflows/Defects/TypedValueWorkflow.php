<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedValueWorkflow
{
    private int $count = 0;
    private int $total;
    private string $label = 'five';

    #[WorkflowMethod]
    public function run(int $mode): \Generator
    {
        yield;
        if ($mode === 0) {
            return $this->total ??= null;
        }
        if ($mode === 1) {
            return $this->size();
        }

        return $this->code();
    }

    private function size(): int
    {
        return $this->label;
    }

    private function code(): int
    {
        if ($this->count > 5) {
            return 1;
        }
    }
}

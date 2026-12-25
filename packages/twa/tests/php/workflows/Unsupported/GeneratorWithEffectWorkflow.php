<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorWithEffectWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        foreach ($this->numbers() as $number) {
            $this->count += $number;
        }

        return $this->count;
    }

    private function numbers(): \Generator
    {
        yield 1;
        yield $this->count;
    }
}

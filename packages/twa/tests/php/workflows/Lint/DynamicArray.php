<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicArray
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        return [$this, $name]();
    }

    private function first(): int
    {
        return time();
    }

    private function second(): int
    {
        return time();
    }
}

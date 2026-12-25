<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalCallablesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [$this->apply(null), $this->apply(fn(int $value) => $value - 1)];
    }

    private function apply(?callable $given): int
    {
        $change = $given ?? [self::class, 'twice'];

        return $change(4);
    }

    private function next(int $value): int
    {
        return $value + 1;
    }

    private static function twice(int $value): int
    {
        return $value * 2;
    }
}

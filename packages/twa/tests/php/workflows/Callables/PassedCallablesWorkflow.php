<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PassedCallablesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            $this->apply([$this, 'next']),
            $this->apply([self::class, 'twice']),
            $this->apply(self::twice(...)),
            $this->apply('abs'),
            $this->apply(null ?? [$this, 'next']),
        ];
    }

    private function apply(callable $change): int
    {
        return array_map($change, [$change(-4)])[0];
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

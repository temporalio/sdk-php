<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedSpreadWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            $this->pair(...['b' => 2, 'a' => 1]),
            $this->pair(1, ...['b' => 3]),
            $this->pair(...['a' => 4], b: 5),
            $this->pair(...[6], b: 7),
            $this->pair(...['a' => 8]),
        ];
    }

    private function pair(int $a, int $b = 9): int
    {
        return $a * 10 + $b;
    }
}

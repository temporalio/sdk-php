<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OwnFilterWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();
        foreach (array_filter([1, 2, 3], $this->isOdd(...)) as $number) {
            yield $activities->report("order {$number}");
        }
    }

    private function isOdd(int $number): bool
    {
        return $number !== 2;
    }
}

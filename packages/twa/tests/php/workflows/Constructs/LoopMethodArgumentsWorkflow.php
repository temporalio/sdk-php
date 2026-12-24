<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopMethodArgumentsWorkflow
{
    private int $position = 0;

    private int $total = 0;

    #[WorkflowMethod('LoopMethodArguments')]
    public function run()
    {
        $rows = [3, 4];
        yield Workflow::timer(1);
        $results = [];
        for ($i = 0; $i < 2; ++$i) {
            $this->add($rows[$i], $this->next());
            $this->add(right: $rows[$i], left: $this->next());
            $this->add(...[$rows[$i], $this->next(), $i]);
            $this->change($results, $rows[$i]);
            (new LoopMethodArgumentsItem($rows[$i], $this->next()))->add($results, $rows[$i]);
        }

        return [$results, $this->total];
    }

    private function add(int $left, int $right, int $last = 5): void
    {
        $this->total = $this->total * 10 + $left * $last - $right;
    }

    private function change(array &$results, int $value): void
    {
        $results[] = $value;
    }

    private function next(): int
    {
        return ++$this->position;
    }
}

final class LoopMethodArgumentsItem
{
    private int $sum;

    public function __construct(int $left, int $right)
    {
        $this->sum = $left * 10 + $right;
    }

    public function add(array $results, int $value): int
    {
        $this->sum += \count($results) + $value;

        return $this->sum;
    }
}

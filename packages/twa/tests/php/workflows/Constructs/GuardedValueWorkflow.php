<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GuardedValueWorkflow
{
    private GuardedValueHolder $holder;

    private ?GuardedValueHolder $other = null;

    public function __construct()
    {
        $this->holder = new GuardedValueHolder();
        foreach ([1, 2] as $round) {
            $none = $round === 1 ? null : new GuardedValueHolder();
            $this->holder->last = $none?->size;
            $this->holder->items[] = $none?->size;
            $this->holder->items[] = $this->other?->size ?? 9;
            $this->holder->items[] = $none === null ? 7 : $none->size;
            $this->holder->items[] = $none !== null && $none->size === 4;
        }
    }

    #[WorkflowMethod('GuardedValue')]
    public function run()
    {
        yield Workflow::timer(1);
        $rows = [1, 2];
        $all = [];
        $add = static fn(?int $a, int $b): ?int => $a === null ? $b : $a + $b;
        for ($i = 0; $i < 2; ++$i) {
            $none = $i === 0 ? null : new GuardedValueHolder();
            $all[] = $add($none?->size, $rows[$i]);
            $all[] = $add($none === null ? null : $none->size, $rows[$i]);
        }

        return [$this->holder->last, $this->holder->items, $all];
    }
}

final class GuardedValueHolder
{
    public ?int $last = 0;

    public int $size = 4;

    public array $items = [];
}

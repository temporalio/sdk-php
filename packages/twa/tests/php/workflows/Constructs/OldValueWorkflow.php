<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OldValueWorkflow
{
    private OldValueHolder $holder;

    public function __construct()
    {
        $this->holder = new OldValueHolder();
        $i = 5;
        foreach ([1] as $round) {
            if ($round === 1) {
                $this->holder->last = $i++;
            }
            if ($round === 1) {
                $this->holder->items[] = $i++;
            }
            if ($round === 1) {
                $this->holder->keyed[$i++] = 1;
            }
        }
    }

    #[WorkflowMethod('OldValue')]
    public function run()
    {
        yield Workflow::timer(1);

        return [$this->holder->last, $this->holder->items, $this->holder->keyed];
    }
}

final class OldValueHolder
{
    public int $last = 0;

    public array $items = [];

    public array $keyed = [];
}

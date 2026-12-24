<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EarlyMessagesWorkflow
{
    private int $total;

    #[WorkflowInit]
    public function __construct(int $total)
    {
        $this->total = $total + Workflow::getInput()->getValue(0, 'int');
    }

    #[Workflow\SignalMethod('add')]
    public function add(int $value): void
    {
        $this->total += $value;
    }

    #[Workflow\UpdateMethod('double')]
    public function double(): int
    {
        return $this->total *= 2;
    }

    #[WorkflowMethod('EarlyMessages')]
    public function run(int $total)
    {
        $first = $this->total;
        Workflow::registerSignal('late', fn(int $value) => $this->total -= $value);
        yield Workflow::timer(1);

        return [$first, $this->total];
    }
}

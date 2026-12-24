<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

interface Resettable
{
    #[Workflow\UpdateMethod('reset')]
    public function reset(int $value): int;
}

trait Tagged
{
    private string $tag = '';

    #[Workflow\SignalMethod('tag')]
    abstract public function tag(string $tag): void;
}

abstract class Counter
{
    protected int $total = 0;

    #[Workflow\SignalMethod('add')]
    abstract public function add(int $value): void;
}

#[WorkflowInterface]
final class InheritedHandlersWorkflow extends Counter implements Resettable
{
    use Tagged;

    public function add(int $value): void
    {
        $this->total += $value;
    }

    public function reset(int $value): int
    {
        return $this->total = $value;
    }

    public function tag(string $tag): void
    {
        $this->tag = $tag;
    }

    #[WorkflowMethod('InheritedHandlers')]
    public function run()
    {
        yield Workflow::timer(1);

        return [$this->total, $this->tag];
    }
}

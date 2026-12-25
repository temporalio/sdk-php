<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HandlerPhpErrorWorkflow
{
    private int $count = 0;
    private bool $done = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->done);

        return $this->count;
    }

    #[SignalMethod]
    public function poke(): void
    {
        $this->done = true;
        $this->count = 'wrong';
    }

    #[UpdateMethod]
    public function touch(): int
    {
        $this->done = true;
        $this->count = 'wrong';

        return 1;
    }

    #[QueryMethod]
    public function peek(): int
    {
        return 'big';
    }
}

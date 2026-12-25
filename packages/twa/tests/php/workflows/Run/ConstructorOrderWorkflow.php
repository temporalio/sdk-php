<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConstructorOrderWorkflow
{
    private int $n = 0;

    public function __construct()
    {
        $this->n = 2;
    }

    #[WorkflowMethod]
    public function run(): int
    {
        return $this->n;
    }

    #[SignalMethod]
    public function signal(): void
    {
        $this->n++;
    }

    #[UpdateMethod]
    public function update(): void
    {
        $this->n++;
    }
}

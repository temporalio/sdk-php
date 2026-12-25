<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HandlerOrderWorkflow
{
    private string $order = '';

    #[WorkflowMethod]
    public function run(): string
    {
        return $this->order . 'M';
    }

    #[SignalMethod]
    public function signal(): void
    {
        $this->order .= 'S';
    }

    #[UpdateMethod]
    public function update(): void
    {
        $this->order .= 'U';
    }
}

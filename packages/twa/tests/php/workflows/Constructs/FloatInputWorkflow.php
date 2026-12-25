<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FloatInputWorkflow
{
    private Position $position;
    private float $factor;

    #[WorkflowMethod]
    public function run(Position $position, float $factor)
    {
        $this->position = $position;
        $this->factor = $factor;
        yield Workflow::timer(1);

        return [$this->position->angle, $this->factor];
    }

    #[SignalMethod]
    public function move(Position $position, float $factor): void
    {
        $this->position = $position;
        $this->position->x = $this->position->width + intval(sin($this->position->angle) * $this->position->length);
        $this->position->angle = $this->position->angle + cos($this->position->angle) * $factor;
        $this->factor = $factor;
    }
}

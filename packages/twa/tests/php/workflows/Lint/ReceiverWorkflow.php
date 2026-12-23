<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class ClockSource
{
    public function tick() { return time(); }
    public function stamp() { return hrtime(); }
}

#[WorkflowInterface]
final class ReceiverWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [$this->read(new ClockSource()), ($this->clock)->stamp()];
    }

    public function __construct(private ClockSource $clock = new ClockSource()) {}

    private function read(ClockSource $source)
    {
        return $source->tick();
    }
}

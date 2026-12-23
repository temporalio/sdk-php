<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WatchWorkflow
{
    private int $reads = 0;

    public int $watched = 7 {
        get {
            ++$this->reads;
            return $this->watched;
        }
    }

    public int $virtual {
        get => ++$this->reads;
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return $this->reads;
    }
}

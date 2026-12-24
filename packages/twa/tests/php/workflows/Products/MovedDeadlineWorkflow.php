<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MovedDeadlineWorkflow
{
    private Deadline $deadline;

    public function __construct()
    {
        $this->deadline = new Deadline(5);
    }

    #[WorkflowMethod('MovedDeadline')]
    public function run()
    {
        return yield ($this->deadline)();
    }

    #[SignalMethod]
    public function move(int $seconds): void
    {
        $this->deadline->move($seconds);
    }
}

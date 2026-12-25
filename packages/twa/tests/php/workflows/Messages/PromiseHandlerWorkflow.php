<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PromiseHandlerWorkflow
{
    private int $total = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        $late = Workflow::timer(2);
        Workflow::registerSignal('add', function (int $value) use ($late) {
            yield $late;
            $this->total += $value;
        });
        yield Workflow::timer(3);
        yield Workflow::timer(4);
        yield Workflow::await(fn() => $this->total > 0);

        return $this->total;
    }
}

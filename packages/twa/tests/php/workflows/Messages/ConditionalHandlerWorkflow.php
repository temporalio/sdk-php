<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConditionalHandlerWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('ConditionalHandler')]
    public function run()
    {
        $isOpen = yield Workflow::executeActivity('Shop.isOpen');
        if ($isOpen) {
            $this->listen();
        }
        $count = 0;
        Workflow::registerSignal('count', function (int $value) use (&$count) {
            yield Workflow::timer(1);
            $count += $value;
            $this->total = $count;
        });
        yield Workflow::timer(5);
        $count++;

        return [$this->total, $count];
    }

    private function listen(): void
    {
        $factor = 10;
        Workflow::registerSignal('add', function (int $value) use ($factor) {
            $this->total += $value * $factor;
        });
    }
}

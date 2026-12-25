<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RegisteredWarning
{
    private int $total = 0;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::registerSignal('add', function (array $order): void {
            $this->total += $this->price($order);
        });
        Workflow::registerSignal('addLater', function (array $order) {
            yield Workflow::timer(1);
            $this->total += $this->price($order);
        });
        yield Workflow::await(fn() => $this->total > 0);

        return $this->total;
    }

    private function price(array $order): int
    {
        return (int) $order['price'];
    }
}

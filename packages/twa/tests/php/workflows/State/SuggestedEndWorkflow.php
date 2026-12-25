<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SuggestedEndWorkflow
{
    private array $orders = [];

    #[WorkflowMethod('SuggestedEnd')]
    public function run(array $orders = [])
    {
        $this->orders = [...$orders, ...$this->orders];
        while (true) {
            if ($this->orders !== []) {
                yield from $this->ship();
                continue;
            }
            if (Workflow::getInfo()->shouldContinueAsNew) {
                return yield Workflow::continueAsNew('SuggestedEnd', [$this->orders]);
            }
            yield Workflow::await(fn(): bool => $this->orders !== [] || Workflow::getInfo()->shouldContinueAsNew);
        }
    }

    #[SignalMethod]
    public function order(string $order): void
    {
        $this->orders[] = $order;
    }

    private function ship(): \Generator
    {
        yield Workflow::executeActivity('ship', [\array_shift($this->orders)]);
    }
}

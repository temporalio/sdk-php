<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

abstract class DynamicHandlers
{
    private int $total = 0;

    protected function listen(): void
    {
        $calls = 0;
        Workflow::registerDynamicUpdate(function (string $name, ValuesInterface $values) use (&$calls): int {
            ++$calls;
            $this->total += $values->getValue(0, 'int');

            return $calls + $this->total;
        });
        Workflow::registerDynamicSignal($this->add(...));
    }

    private function add(string $name, ValuesInterface $values): void
    {
        $this->total += $values->getValue(0, 'int');
    }

    protected function total(): int
    {
        return $this->total;
    }
}

#[WorkflowInterface]
final class InheritedDynamicWorkflow extends DynamicHandlers
{
    #[WorkflowMethod('InheritedDynamic')]
    public function run()
    {
        $this->listen();
        yield Workflow::timer(5);

        return $this->total();
    }
}

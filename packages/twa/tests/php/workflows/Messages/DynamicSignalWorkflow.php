<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicSignalWorkflow
{
    private array $log = [];

    #[Workflow\SignalMethod('stop')]
    public function stop(): void
    {
        $this->log[] = 'stop';
    }

    #[WorkflowMethod('DynamicSignal')]
    public function run()
    {
        yield Workflow::timer(1);
        Workflow::registerDynamicSignal(function (string $name, ValuesInterface $values) {
            yield Workflow::timer(1);
            $this->log[] = $name;
            $this->log[] = $values->count();
            $this->log[] = $values->getValue(0, 'int');
        });
        yield Workflow::timer(1);
        Workflow::registerSignal('add', fn(int $value) => $this->log[] = $value);
        yield Workflow::await(fn() => $this->log !== []);

        return $this->log;
    }
}

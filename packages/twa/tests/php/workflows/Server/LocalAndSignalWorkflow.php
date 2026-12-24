<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalAndSignalWorkflow
{
    private array $order = [];

    #[WorkflowMethod('LocalAndSignal')]
    public function run()
    {
        $local = Workflow::newActivityStub(LabLocalActivity::class, LocalActivityOptions::new()->withStartToCloseTimeout(30));
        $this->order[] = yield $local->fail();
        yield Workflow::await(fn(): bool => \count($this->order) === 2);

        return $this->order;
    }

    #[SignalMethod]
    public function note(): void
    {
        $this->order[] = 'note';
    }
}

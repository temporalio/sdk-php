<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class Saga
{
    public function onCancel(string $reason): void {}

    public function check(string $reason): void {}

    public function __invoke(): int
    {
        return 1;
    }

    public static function status(): string
    {
        return 'open';
    }

    public function listen(): void
    {
        Workflow::registerSignal('listen', $this->onCancel(...));
    }
}

abstract class SagaWorkflow
{
    protected function onClose(): void {}
}

trait Pauses
{
    public function pause(): void {}
}

#[WorkflowInterface]
final class UnboundHandlerWorkflow extends SagaWorkflow
{
    use Pauses;

    private Saga $saga;

    public function __construct()
    {
        $this->saga = new Saga();
    }

    #[WorkflowMethod]
    public function run()
    {
        $held = $this->saga->onCancel(...);
        Workflow::registerSignal('cancel', [$this->saga, 'onCancel']);
        Workflow::registerSignal('held', $held);
        Workflow::registerSignal('close', $this->onClose(...));
        Workflow::registerUpdate('change', $this->own(...), $this->saga->check(...));
        Workflow::registerQuery('status', Saga::status(...));
        Workflow::registerQuery('count', handler: $this->saga);
        $this->saga->listen();

        Workflow::registerSignal('own', [$this, 'own']);
        Workflow::registerSignal('pause', $this->pause(...));
        Workflow::registerSignal('arrow', fn(string $reason) => $this->saga->onCancel($reason));
        Workflow::registerDynamicSignal($this->saga->onCancel(...));
        yield Workflow::timer(1);
    }

    private function own(string $reason): void {}
}

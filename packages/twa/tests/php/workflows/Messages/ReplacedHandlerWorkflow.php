<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplacedHandlerWorkflow
{
    private string $log = '';

    #[Workflow\SignalMethod('go')]
    public function go(): void
    {
        $this->log .= 'a';
    }

    #[WorkflowMethod('ReplacedHandler')]
    public function run()
    {
        yield Workflow::timer(1);
        Workflow::registerSignal('go', fn() => $this->log .= 'b');
        yield Workflow::timer(1);
        Workflow::registerSignal('go', $this->last(...));
        yield Workflow::await(fn() => $this->log !== '');

        return $this->log;
    }

    private function last(): void
    {
        $this->log .= 'c';
    }
}

<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedRegistrationWorkflow
{
    private string $log = '';

    #[WorkflowMethod('NestedRegistration')]
    public function run()
    {
        yield Workflow::timer(1);
        Workflow::registerSignal('open', function (string $name) {
            $this->log .= $name;
            Workflow::registerSignal('add', fn(string $name) => $this->log .= $name);
        });
        yield Workflow::await(fn() => $this->log !== '');

        return $this->log;
    }
}

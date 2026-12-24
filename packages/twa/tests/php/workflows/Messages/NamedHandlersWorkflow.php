<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedHandlersWorkflow
{
    private string $log = '';

    #[WorkflowMethod('NamedHandlers')]
    public function run(array $names)
    {
        foreach ($names as $name) {
            $handler = function () use ($name) {
                $this->log .= $name;
            };
            Workflow::registerSignal($name, $handler);
        }
        yield Workflow::await(fn() => $this->log !== '');

        return $this->log;
    }
}

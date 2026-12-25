<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CalculatedName
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        Workflow::registerSignal($name, static function (): void {});
    }
}

<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicTypeErrorWorkflow
{
    #[WorkflowMethod('DynamicTypeError')]
    public function run()
    {
        Workflow::registerDynamicSignal(function (string $name, ValuesInterface $values): void {
            throw new \TypeError($name);
        });
        Workflow::registerDynamicUpdate(function (string $name, ValuesInterface $values): void {
            throw new \TypeError($name);
        });
        yield Workflow::timer(1);
    }
}

<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicQueryWorkflow
{
    #[Workflow\QueryMethod('known')]
    public function known(): string
    {
        return 'declared';
    }

    #[WorkflowMethod('DynamicQuery')]
    public function run()
    {
        yield Workflow::timer(1);
        Workflow::registerDynamicQuery(static fn(string $name, ValuesInterface $values) => $name . $values->count());
        yield Workflow::timer(1);
    }
}

<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IntegersWorkflow
{
    #[WorkflowMethod('Integers')]
    public function run(string $text, ?int $none)
    {
                yield Workflow::timer(1);

                return [(int) $text, intval('12'), (int) " -7x\n", (int) '', (int) '+5', (int) 'x1', (int) $none, (int) true, (int) null, strval(5), boolval('0')];
    }
}

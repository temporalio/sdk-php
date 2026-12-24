<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LongNumberWorkflow
{
    #[WorkflowMethod('LongNumber')]
    public function run(string $text)
    {
        yield Workflow::timer(1);

        return [(int) $text, (int) '1234567890123', (int) '1e12', (int) '5'];
    }
}

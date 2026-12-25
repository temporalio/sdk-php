<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownDivisorWorkflow
{
    #[WorkflowMethod('UnknownDivisor')]
    public function run(string $text)
    {
        yield Workflow::timer(1);

        return [7 % (int) $text, 7 << json_decode($text)];
    }
}

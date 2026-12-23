<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class WaitingLabel
{
    public function __toString(): string
    {
        Workflow::timer(1);

        return 'a';
    }
}

#[WorkflowInterface]
final class CommandInTextWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $label = 'x ' . new WaitingLabel();

        return $label;
    }
}

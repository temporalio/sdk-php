<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

interface WaitingTextPart
{
}

final class WaitingText
{
    public function __construct(public WaitingTextPart $part, public string $name)
    {
    }

    public function __toString(): string
    {
        Workflow::timer(1);

        return 'a';
    }
}

#[WorkflowInterface]
final class UnknownObjectTextWorkflow
{
    #[WorkflowMethod]
    public function run(WaitingText $input)
    {
        return 'x ' . $input;
    }
}

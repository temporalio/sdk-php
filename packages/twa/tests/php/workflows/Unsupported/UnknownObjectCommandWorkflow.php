<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

interface WaitingInputPart
{
}

final class WaitingInput
{
    public function __construct(public WaitingInputPart $part, public string $name)
    {
    }

    public function wait(): void
    {
        Workflow::timer(1);
    }
}

#[WorkflowInterface]
final class UnknownObjectCommandWorkflow
{
    #[WorkflowMethod]
    public function run(WaitingInput $input)
    {
        $input->wait();

        return 'done';
    }
}

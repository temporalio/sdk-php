<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

interface WaitingCountPart
{
}

final class WaitingCount implements \Countable
{
    public function __construct(public WaitingCountPart $part, public string $name)
    {
    }

    public function count(): int
    {
        Workflow::timer(1);

        return 1;
    }
}

#[WorkflowInterface]
final class UnknownObjectCountWorkflow
{
    #[WorkflowMethod]
    public function run(WaitingCount $input)
    {
        return \count($input);
    }
}
